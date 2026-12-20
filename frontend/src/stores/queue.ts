import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { api } from '../lib/api'
import { askDestination, type Destination } from '../lib/destination'
import { basename, formatFromPath, plain, uid } from '../lib/format'
import { i18n } from '../i18n'
import type {
  CommandError,
  ConvertOptions,
  ConvertReport,
  DeviceProfile,
  Format,
  Progress,
} from '../lib/types'
import { toCommandError } from '../lib/types'
import { useSettingsStore } from './settings'
import { useUiStore } from './ui'

export type ItemStatus =
  | 'inspecting'
  | 'ready'
  | 'needsPassword'
  | 'queued'
  | 'converting'
  | 'done'
  | 'skipped'
  | 'error'
  | 'cancelled'
  | 'invalid'

/** Destino e opções fixados no momento em que o usuário mandou converter. */
export interface ConvertJob extends Destination {
  profile: DeviceProfile
  options: ConvertOptions
}

export interface QueueItem {
  id: string
  /** Um arquivo, ou vários BMPs que formam um documento (na ordem atual). */
  inputs: string[]
  name: string
  size: number
  format: Format | null
  pages: number | null
  hasText: boolean | null
  status: ItemStatus
  progress: Progress | null
  error: CommandError | null
  report: ConvertReport | null
  job: ConvertJob | null
  /** Senha do PDF, apenas em memória. */
  password: string | null
}

const FINISHED: ItemStatus[] = ['done', 'skipped', 'cancelled', 'error', 'invalid']
const RUNNABLE: ItemStatus[] = ['ready', 'cancelled', 'error']

export const useQueueStore = defineStore('queue', () => {
  const items = ref<QueueItem[]>([])
  const selectedId = ref<string | null>(null)
  const running = ref(false)
  const ignored = ref(0)
  /** Janela de destino aberta: evita abrir uma segunda. */
  let asking = false

  const selected = computed(() => items.value.find((i) => i.id === selectedId.value) ?? null)
  const counts = computed(() => {
    const c = { total: items.value.length, ready: 0, done: 0, error: 0, active: 0 }
    for (const i of items.value) {
      if (i.status === 'ready') c.ready++
      if (i.status === 'done') c.done++
      if (i.status === 'error' || i.status === 'invalid') c.error++
      if (i.status === 'converting' || i.status === 'queued') c.active++
    }
    return c
  })
  const canConvert = computed(() => items.value.some((i) => i.status === 'ready'))

  function find(id: string) {
    return items.value.find((i) => i.id === id)
  }

  function newItem(inputs: string[]): QueueItem {
    const first = inputs[0] ?? ''
    return {
      id: uid('item'),
      inputs,
      name: inputs.length > 1 ? `${basename(first)} +${inputs.length - 1}` : basename(first),
      size: 0,
      format: formatFromPath(first),
      pages: inputs.length > 1 ? inputs.length : null,
      hasText: null,
      status: 'inspecting',
      progress: null,
      error: null,
      report: null,
      job: null,
      password: null,
    }
  }

  /** Valida cada arquivo no backend (assinatura, estrutura e limites). */
  async function inspect(item: QueueItem) {
    item.status = 'inspecting'
    item.error = null
    try {
      let size = 0
      let pages = 0
      for (const [idx, path] of item.inputs.entries()) {
        const info = await api.inspectFile(path, item.password)
        size += info.size
        if (idx === 0) {
          item.format = info.format
          item.hasText = info.hasText
          if (item.inputs.length === 1) item.name = basename(path)
        }
        if (info.needsPassword) {
          item.status = 'needsPassword'
          item.size = size
          return
        }
        pages += info.pages ?? 0
      }
      item.size = size
      item.pages = item.inputs.length > 1 ? item.inputs.length : pages || null
      item.status = 'ready'
    } catch (e) {
      item.error = toCommandError(e)
      item.status = item.error.code === 'wrong_password' ? 'needsPassword' : 'invalid'
    }
  }

  /** Adiciona caminhos. BMPs adicionados juntos formam um documento, em ordem natural. */
  async function addPaths(paths: string[]) {
    const seen = new Set(items.value.flatMap((i) => i.inputs))
    const supported: string[] = []
    let skipped = 0
    for (const p of paths) {
      if (seen.has(p)) continue
      seen.add(p)
      if (formatFromPath(p)) supported.push(p)
      else skipped++
    }
    ignored.value = skipped
    const bmps = supported.filter((p) => formatFromPath(p) === 'bmp')
    const others = supported.filter((p) => formatFromPath(p) !== 'bmp')
    const created: QueueItem[] = others.map((p) => newItem([p]))
    if (bmps.length > 1) {
      let ordered = bmps
      try {
        ordered = await api.naturalSort(bmps)
      } catch {
        // A interface mantém a ordem recebida se o backend não responder.
      }
      created.push(newItem(ordered))
    } else if (bmps.length === 1) {
      created.push(newItem(bmps))
    }
    items.value.push(...created)
    if (!selectedId.value && created[0]) selectedId.value = created[0].id
    // Inspeção com concorrência limitada para não travar arquivos grandes.
    const reactiveItems = created.map((c) => find(c.id)).filter((x): x is QueueItem => !!x)
    const workers = Array.from({ length: Math.min(2, reactiveItems.length) }, async () => {
      while (reactiveItems.length) {
        const next = reactiveItems.shift()
        if (next) await inspect(next)
      }
    })
    await Promise.all(workers)
  }

  async function unlock(id: string, password: string) {
    const item = find(id)
    if (!item) return
    item.password = password
    await inspect(item)
  }

  function remove(id: string) {
    const item = find(id)
    if (!item || item.status === 'converting') return
    items.value = items.value.filter((i) => i.id !== id)
    if (selectedId.value === id) selectedId.value = items.value[0]?.id ?? null
  }

  function clearFinished() {
    items.value = items.value.filter((i) => !FINISHED.includes(i.status))
    if (selectedId.value && !find(selectedId.value)) selectedId.value = items.value[0]?.id ?? null
  }

  function moveInput(id: string, index: number, delta: -1 | 1) {
    const item = find(id)
    if (!item || item.status === 'converting') return
    const j = index + delta
    if (j < 0 || j >= item.inputs.length) return
    const arr = [...item.inputs]
    const a = arr[index]
    const b = arr[j]
    if (a === undefined || b === undefined) return
    arr[index] = b
    arr[j] = a
    item.inputs = arr
  }

  /** Separa um grupo de BMPs em itens independentes. */
  function split(id: string) {
    const item = find(id)
    if (!item || item.inputs.length < 2 || item.status === 'converting') return
    const idx = items.value.indexOf(item)
    const parts = item.inputs.map((p) => newItem([p]))
    items.value.splice(idx, 1, ...parts)
    selectedId.value = parts[0]?.id ?? null
    parts.forEach((p) => {
      const r = find(p.id)
      if (r) void inspect(r)
    })
  }

  async function convertItem(item: QueueItem) {
    const job = item.job
    if (!job) {
      item.status = 'ready'
      return
    }
    item.status = 'converting'
    item.error = null
    item.report = null
    item.progress = { stage: 'validating', done: 0, total: 1 }
    try {
      item.report = await api.convert(
        item.id,
        {
          inputs: item.inputs,
          outputDir: job.outputDir,
          outputStem: job.outputStem,
          profile: job.profile,
          options: job.options,
          conflict: job.conflict,
          password: item.password,
        },
        null,
        (e) => {
          if (e.event === 'progress') item.progress = e.data
        },
      )
      item.status = item.report.skipped ? 'skipped' : 'done'
    } catch (e) {
      item.error = toCommandError(e)
      item.status = item.error.code === 'cancelled' ? 'cancelled' : 'error'
    } finally {
      item.progress = null
    }
  }

  /** Processa os itens na fila, um por vez (cada conversão já usa vários núcleos). */
  async function drain() {
    if (running.value) return
    running.value = true
    try {
      for (;;) {
        const next = items.value.find((i) => i.status === 'queued')
        if (!next) break
        await convertItem(next)
      }
    } finally {
      running.value = false
    }
  }

  /** Pergunta onde salvar e converte. Se o usuário cancelar a janela, nada muda. */
  async function start(ids: string[]) {
    const { settings, profile } = useSettingsStore()
    const pending = ids.map(find).filter((i): i is QueueItem => i?.status === 'ready')
    if (asking || !profile || !pending.length) return
    const { t } = i18n.global
    const fixed = { profile: plain(profile), options: plain(settings.options) }
    let destination: Destination | null = null
    asking = true
    try {
      destination = await askDestination({
        documents: pending.map((i) => i.inputs),
        target: fixed.options.target,
        suggestedDir: settings.outputDir,
        conflict: settings.conflict,
        titles: { file: t('outputs.saveTitle'), folder: t('outputs.folderTitle') },
      })
    } catch (e) {
      useUiStore().notify(toCommandError(e).message, 'error')
    } finally {
      asking = false
    }
    if (!destination) return
    for (const { id } of pending) {
      const live = find(id)
      if (live?.status !== 'ready') continue
      live.job = { ...destination, ...fixed }
      live.status = 'queued'
    }
    await drain()
  }

  async function convertAll() {
    if (running.value) return
    await start(items.value.filter((i) => i.status === 'ready').map((i) => i.id))
  }

  async function retry(id: string) {
    const item = find(id)
    if (!item || !RUNNABLE.includes(item.status)) return
    if (item.status !== 'ready') await inspect(item)
    await start([id])
  }

  async function cancel(id: string) {
    const item = find(id)
    if (!item) return
    if (item.status === 'converting') await api.cancelJob(item.id)
    else if (item.status === 'queued') item.status = 'cancelled'
  }

  async function cancelAll() {
    for (const i of items.value) {
      if (i.status === 'queued') i.status = 'cancelled'
    }
    const active = items.value.find((i) => i.status === 'converting')
    if (active) await api.cancelJob(active.id)
  }

  function select(id: string | null) {
    selectedId.value = id
  }

  function selectRelative(delta: number) {
    if (!items.value.length) return
    const idx = items.value.findIndex((i) => i.id === selectedId.value)
    const next = Math.min(items.value.length - 1, Math.max(0, idx + delta))
    selectedId.value = items.value[next]?.id ?? null
  }


  return {
    items,
    selectedId,
    selected,
    running,
    ignored,
    counts,
    canConvert,
    addPaths,
    unlock,
    remove,
    clearFinished,
    moveInput,
    split,
    convertAll,
    retry,
    cancel,
    cancelAll,
    select,
    selectRelative,
    inspect,
  }
})

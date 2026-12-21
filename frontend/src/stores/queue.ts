import { defineStore } from 'pinia'
import { computed, markRaw, ref } from 'vue'
import { api } from '../lib/api'
import { formatBytes, formatFromName, naturalCompare, plain, uid, uuid } from '../lib/format'
import type { CommandError, ConvertOptions, ConvertReport, DeviceProfile, Format, Progress } from '../lib/types'
import { toCommandError } from '../lib/types'
import { useSettingsStore } from './settings'

export type ItemStatus =
  | 'uploading'
  | 'inspecting'
  | 'ready'
  | 'needsPassword'
  | 'queued'
  | 'converting'
  | 'done'
  | 'error'
  | 'cancelled'
  | 'invalid'

/** Opções fixadas no momento em que o usuário mandou converter. */
export interface ConvertJob {
  profile: DeviceProfile
  options: ConvertOptions
}

export interface InputFile {
  /** Reconhece o mesmo arquivo adicionado duas vezes. */
  key: string
  name: string
  size: number
  file: File
  /** Identificador no servidor; `null` enquanto não foi enviado. */
  id: string | null
}

export interface QueueItem {
  id: string
  /** Um arquivo, ou vários BMPs que formam um documento (na ordem atual). */
  inputs: InputFile[]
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
  /** Conversão em andamento ou concluída, usada para cancelar e baixar. */
  jobId: string | null
  /** Senha do PDF, apenas em memória. */
  password: string | null
}

const FINISHED: ItemStatus[] = ['done', 'cancelled', 'error', 'invalid']
const RUNNABLE: ItemStatus[] = ['ready', 'cancelled', 'error']
/** Estados em que os arquivos do item estão em uso e a ordem não pode mudar. */
const BUSY: ItemStatus[] = ['uploading', 'inspecting', 'queued', 'converting']
/** Falhas que não dizem respeito ao conteúdo do arquivo: vale tentar de novo. */
const TEMPORARY = ['offline', 'io', 'internal', 'not_found', 'cancelled']

function toInput(file: File): InputFile {
  return {
    key: `${file.name}|${file.size}|${file.lastModified}`,
    name: file.name,
    size: file.size,
    // Um Proxy do Vue no lugar do File seria recusado pelo navegador no envio.
    file: markRaw(file),
    id: null,
  }
}

export const useQueueStore = defineStore('queue', () => {
  const items = ref<QueueItem[]>([])
  const selectedId = ref<string | null>(null)
  const running = ref(false)
  const ignored = ref(0)
  const uploads = new Map<string, AbortController>()

  const selected = computed(() => items.value.find((i) => i.id === selectedId.value) ?? null)
  const counts = computed(() => {
    const c = { total: items.value.length, ready: 0, done: 0, error: 0, active: 0 }
    for (const i of items.value) {
      if (i.status === 'ready') c.ready++
      if (i.status === 'done') c.done++
      if (i.status === 'error' || i.status === 'invalid') c.error++
      if (['uploading', 'converting', 'queued'].includes(i.status)) c.active++
    }
    return c
  })
  const canConvert = computed(() => items.value.some((i) => i.status === 'ready'))

  function find(id: string) {
    return items.value.find((i) => i.id === id)
  }

  function newItem(inputs: InputFile[]): QueueItem {
    const first = inputs[0]?.name ?? ''
    return {
      id: uid('item'),
      inputs,
      name: inputs.length > 1 ? `${first} +${inputs.length - 1}` : first,
      size: inputs.reduce((total, i) => total + i.size, 0),
      format: formatFromName(first),
      pages: inputs.length > 1 ? inputs.length : null,
      hasText: null,
      status: 'uploading',
      progress: null,
      error: null,
      report: null,
      job: null,
      jobId: null,
      password: null,
    }
  }

  /** Apaga do servidor os envios de itens que saíram da fila. Se falhar, o prazo de retenção resolve. */
  function release(inputs: InputFile[]) {
    for (const { id } of inputs) {
      if (id) api.deleteFile(id).catch(() => {})
    }
  }

  /** Envia os arquivos do item que ainda não estão no servidor. */
  async function upload(item: QueueItem, signal: AbortSignal) {
    const max = useSettingsStore().settings.limits.maxFileBytes
    const big = item.inputs.find((i) => i.size > max)
    if (big) {
      const message = `${big.name}: ${formatBytes(big.size)} (máximo: ${formatBytes(max)})`
      throw { code: 'limit_exceeded', message } satisfies CommandError
    }
    let sent = 0
    for (const input of [...item.inputs]) {
      if (!input.id) {
        item.status = 'uploading'
        const before = sent
        const uploaded = await api.uploadFile(
          input.file,
          (n) => (item.progress = { stage: 'uploading', done: before + n, total: item.size }),
          signal,
        )
        input.id = uploaded.id
        // Removido da fila no instante em que o envio terminou.
        if (signal.aborted) release([input])
      }
      sent += input.size
    }
    item.progress = null
  }

  /** Envia o que faltar e valida no servidor (assinatura, estrutura e limites). */
  async function inspect(item: QueueItem) {
    const controller = new AbortController()
    uploads.set(item.id, controller)
    item.error = null
    try {
      await upload(item, controller.signal)
      item.status = 'inspecting'
      let pages = 0
      for (const [idx, input] of item.inputs.entries()) {
        let info
        try {
          info = await api.inspectFile(input.id ?? '', item.password)
        } catch (e) {
          if (toCommandError(e).code !== 'not_found') throw e
          // O servidor apagou o envio (prazo vencido ou reinício): envia de novo.
          input.id = null
          await upload(item, controller.signal)
          item.status = 'inspecting'
          info = await api.inspectFile(input.id ?? '', item.password)
        }
        if (idx === 0) {
          item.format = info.format
          item.hasText = info.hasText
        }
        if (info.needsPassword) {
          item.status = 'needsPassword'
          return
        }
        pages += info.pages ?? 0
      }
      item.pages = item.inputs.length > 1 ? item.inputs.length : pages || null
      item.status = 'ready'
    } catch (e) {
      item.error = toCommandError(e)
      if (item.error.code === 'wrong_password') item.status = 'needsPassword'
      else item.status = TEMPORARY.includes(item.error.code) ? 'error' : 'invalid'
    } finally {
      item.progress = null
      uploads.delete(item.id)
    }
  }

  /** Adiciona arquivos. BMPs adicionados juntos formam um documento, em ordem natural. */
  async function addFiles(files: Iterable<File>) {
    const seen = new Set(items.value.flatMap((i) => i.inputs.map((f) => f.key)))
    const supported: InputFile[] = []
    let skipped = 0
    for (const file of files) {
      const input = toInput(file)
      if (seen.has(input.key)) continue
      seen.add(input.key)
      if (formatFromName(input.name)) supported.push(input)
      else skipped++
    }
    ignored.value = skipped
    const bmps = supported.filter((f) => formatFromName(f.name) === 'bmp')
    const created = supported.filter((f) => !bmps.includes(f)).map((f) => newItem([f]))
    if (bmps.length) created.push(newItem(bmps.sort((a, b) => naturalCompare(a.name, b.name))))
    items.value.push(...created)
    if (!selectedId.value && created[0]) selectedId.value = created[0].id
    // Envio e validação com concorrência limitada para não travar com arquivos grandes.
    const waiting = created.map((c) => c.id)
    const workers = Array.from({ length: Math.min(2, waiting.length) }, async () => {
      for (let id = waiting.shift(); id; id = waiting.shift()) {
        const next = find(id)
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
    uploads.get(id)?.abort()
    release(item.inputs)
    if (selectedId.value === id) selectedId.value = items.value[0]?.id ?? null
  }

  function clearFinished() {
    release(items.value.filter((i) => FINISHED.includes(i.status)).flatMap((i) => i.inputs))
    items.value = items.value.filter((i) => !FINISHED.includes(i.status))
    if (selectedId.value && !find(selectedId.value)) selectedId.value = items.value[0]?.id ?? null
  }

  function moveInput(id: string, index: number, delta: -1 | 1) {
    const item = find(id)
    if (!item || BUSY.includes(item.status)) return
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
    if (!item || item.inputs.length < 2 || BUSY.includes(item.status)) return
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
    item.jobId = uuid()
    item.progress = { stage: 'validating', done: 0, total: 1 }
    try {
      item.report = await api.convert(
        item.jobId,
        {
          inputs: item.inputs.map((i) => i.id ?? ''),
          profile: job.profile,
          options: job.options,
          password: item.password,
        },
        (p) => (item.progress = p),
      )
      item.status = 'done'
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

  /** Coloca os itens prontos na fila, com as opções atuais, e converte. */
  async function start(ids: string[]) {
    const { settings, profile } = useSettingsStore()
    if (!profile) return
    const job: ConvertJob = { profile: plain(profile), options: plain(settings.options) }
    for (const id of ids) {
      const item = find(id)
      if (item?.status !== 'ready') continue
      item.job = job
      item.status = 'queued'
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
    if (item.status === 'converting' && item.jobId) await api.cancelJob(item.jobId)
    else if (item.status === 'queued') item.status = 'cancelled'
  }

  async function cancelAll() {
    for (const i of items.value) {
      if (i.status === 'queued') i.status = 'cancelled'
    }
    const active = items.value.find((i) => i.status === 'converting')
    if (active?.jobId) await api.cancelJob(active.jobId)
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
    addFiles,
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

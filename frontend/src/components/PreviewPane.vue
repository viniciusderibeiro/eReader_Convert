<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ChevronLeft, ChevronRight } from '@lucide/vue'
import StateMessage from './StateMessage.vue'
import { api } from '../lib/api'
import { plain } from '../lib/format'
import { toCommandError, type CommandError, type PreviewResult } from '../lib/types'
import { errorMessage } from '../i18n'
import { useQueueStore } from '../stores/queue'
import { useSettingsStore } from '../stores/settings'

const queue = useQueueStore()
const settings = useSettingsStore()
const { t } = useI18n()

const page = ref(0)
const pageCount = ref(0)
const result = ref<PreviewResult | null>(null)
const loading = ref(false)
const error = ref<CommandError | null>(null)
let requestSeq = 0
let running = false
let pending = false
let timer: ReturnType<typeof setTimeout> | undefined

const item = computed(() => queue.selected)
const previewable = computed(
  () => !!item.value && ['ready', 'queued', 'converting', 'done', 'error', 'cancelled'].includes(item.value.status) && item.value.inputs.every((i) => i.id),
)

/** Tudo o que define a página mostrada; uma chave igual dispensa gerar a imagem de novo. */
const source = computed(() => {
  const it = item.value
  const profile = settings.profile
  if (!it || !profile || !previewable.value) return null
  return { inputs: it.inputs.map((i) => i.id ?? ''), profile, options: settings.settings.options, password: it.password }
})
const sourceKey = computed(() => JSON.stringify(source.value))

// Uma geração por vez: pedidos feitos durante outra viram um só, com a página e as opções atuais.
async function refresh() {
  if (running) {
    pending = true
    return
  }
  if (!source.value) {
    result.value = null
    return
  }
  const seq = ++requestSeq
  const key = sourceKey.value
  const wanted = page.value
  running = true
  loading.value = true
  try {
    const r = await api.previewPage({ ...plain(source.value), page: wanted })
    // Outro arquivo foi selecionado durante a geração: este resultado não serve mais.
    if (seq !== requestSeq) return
    result.value = r
    pageCount.value = r.pageCount
    error.value = null
    // A quantidade de páginas pode diminuir ao mudar as opções; o backend devolve a página válida.
    if (page.value === wanted && key === sourceKey.value) page.value = r.page
    else page.value = Math.min(page.value, r.pageCount - 1)
  } catch (e) {
    if (seq !== requestSeq) return
    error.value = toCommandError(e)
    result.value = null
  } finally {
    running = false
    if (pending) {
      pending = false
      void refresh()
    } else {
      loading.value = false
    }
  }
}

function schedule(delay = 250) {
  clearTimeout(timer)
  timer = setTimeout(refresh, delay)
}

watch([() => item.value?.id, sourceKey], ([id], [previous]) => {
  if (id === previous) {
    // Atraso para agrupar ajustes rápidos nas opções (controles deslizantes).
    schedule()
    return
  }
  requestSeq++
  page.value = 0
  pageCount.value = 0
  result.value = null
  error.value = null
  schedule(0)
})
if (source.value) schedule(0)
onBeforeUnmount(() => {
  clearTimeout(timer)
  pending = false
  requestSeq++
})

function go(delta: number) {
  const next = Math.max(0, Math.min(pageCount.value - 1, page.value + delta))
  if (next !== page.value) {
    page.value = next
    schedule(0)
  }
}

defineExpose({ go })
</script>

<template>
  <section class="flex min-h-0 flex-1 flex-col" :aria-label="t('preview.title')">
    <header class="flex h-9 shrink-0 items-center justify-between px-4">
      <span class="flex items-center gap-2">
        <span class="section-title">{{ t('preview.title') }}</span>
        <span v-if="loading && result" class="preview-busy text-[12px] text-faint" role="status">{{ t('preview.updating') }}</span>
      </span>
      <div v-if="pageCount > 1" class="flex items-center gap-1 text-[12px] text-muted">
        <button type="button" class="icon-btn size-6" :aria-label="t('preview.previous')" :disabled="page === 0" @click="go(-1)"><ChevronLeft :size="14" /></button>
        <span class="tabular-nums">{{ t('preview.pageOf', { page: page + 1, total: pageCount }) }}</span>
        <button type="button" class="icon-btn size-6" :aria-label="t('preview.next')" :disabled="page >= pageCount - 1" @click="go(1)"><ChevronRight :size="14" /></button>
      </div>
    </header>
    <div class="relative min-h-0 flex-1 px-4 pb-4">
      <StateMessage v-if="!item || !previewable" kind="empty" :title="t('preview.empty')" />
      <StateMessage v-else-if="error" kind="error" :title="t('preview.error')" :hint="`${errorMessage(error.code)} ${error.message}`" />
      <StateMessage v-else-if="!result" kind="loading" :title="t('preview.loading')" />
      <div v-else class="grid h-full grid-cols-2 gap-4" :aria-busy="loading">
        <figure class="flex min-h-0 flex-col gap-1.5">
          <figcaption class="text-[12px] text-muted">{{ t('preview.original') }}</figcaption>
          <div class="flex min-h-0 flex-1 items-center justify-center rounded-md bg-surface p-2">
            <img :src="`data:image/png;base64,${result.original}`" :alt="t('preview.original')" class="max-h-full max-w-full object-contain shadow" draggable="false" />
          </div>
        </figure>
        <figure class="flex min-h-0 flex-col gap-1.5">
          <figcaption class="text-[12px] text-muted">{{ t('preview.simulated') }} · {{ result.width }}×{{ result.height }}</figcaption>
          <div class="flex min-h-0 flex-1 items-center justify-center rounded-md bg-surface p-2">
            <img
              :src="`data:image/png;base64,${result.simulated}`"
              :alt="t('preview.simulated')"
              class="max-h-full max-w-full object-contain shadow [image-rendering:pixelated]"
              :style="{ aspectRatio: `${result.width} / ${result.height}` }"
              draggable="false"
            />
          </div>
        </figure>
      </div>
    </div>
  </section>
</template>

<style scoped>
/* O aviso só aparece em gerações demoradas, para não piscar nas rápidas. */
.preview-busy {
  animation: preview-busy 0s 400ms both;
}
@keyframes preview-busy {
  from { visibility: hidden; }
  to { visibility: visible; }
}
</style>

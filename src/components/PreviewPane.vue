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
const result = ref<PreviewResult | null>(null)
const loading = ref(false)
const error = ref<CommandError | null>(null)
let requestSeq = 0
let timer: ReturnType<typeof setTimeout> | undefined

const item = computed(() => queue.selected)
const previewable = computed(
  () => !!item.value && ['ready', 'done', 'skipped', 'error', 'cancelled'].includes(item.value.status),
)

// Pré-visualização sob demanda, com atraso para agrupar ajustes rápidos nas opções.
async function refresh() {
  const it = item.value
  const profile = settings.profile
  if (!it || !profile || !previewable.value) {
    result.value = null
    return
  }
  const seq = ++requestSeq
  loading.value = true
  error.value = null
  try {
    const r = await api.previewPage({
      inputs: it.inputs,
      page: page.value,
      profile,
      options: plain(settings.settings.options),
      password: it.password,
    })
    if (seq !== requestSeq) return
    result.value = r
    page.value = r.page
  } catch (e) {
    if (seq !== requestSeq) return
    error.value = toCommandError(e)
    result.value = null
  } finally {
    if (seq === requestSeq) loading.value = false
  }
}

function schedule(delay = 250) {
  clearTimeout(timer)
  timer = setTimeout(refresh, delay)
}

watch(() => item.value?.id, () => { page.value = 0; result.value = null; schedule(0) })
watch(() => [item.value?.status, item.value?.inputs], () => schedule(0), { deep: true })
watch(() => [settings.settings.options, settings.profile], () => schedule(), { deep: true })
onBeforeUnmount(() => clearTimeout(timer))

function go(delta: number) {
  const total = result.value?.pageCount ?? 1
  const next = Math.min(total - 1, Math.max(0, page.value + delta))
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
      <span class="section-title">{{ t('preview.title') }}</span>
      <div v-if="result && result.pageCount > 1" class="flex items-center gap-1 text-[12px] text-muted">
        <button type="button" class="icon-btn size-6" :aria-label="t('preview.previous')" :disabled="page === 0 || loading" @click="go(-1)"><ChevronLeft :size="14" /></button>
        <span class="tabular-nums">{{ t('preview.pageOf', { page: page + 1, total: result.pageCount }) }}</span>
        <button type="button" class="icon-btn size-6" :aria-label="t('preview.next')" :disabled="page >= result.pageCount - 1 || loading" @click="go(1)"><ChevronRight :size="14" /></button>
      </div>
    </header>
    <div class="relative min-h-0 flex-1 px-4 pb-4">
      <StateMessage v-if="!item || !previewable" kind="empty" :title="t('preview.empty')" />
      <StateMessage v-else-if="error" kind="error" :title="t('preview.error')" :hint="`${errorMessage(error.code)} ${error.message}`" />
      <StateMessage v-else-if="!result" kind="loading" :title="t('preview.loading')" />
      <div v-else class="grid h-full grid-cols-2 gap-4" :class="loading && 'opacity-60'">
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

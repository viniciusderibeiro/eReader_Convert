<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  CircleAlert, CircleCheck, CircleSlash, Download, FileText, Images, Lock, LoaderCircle, RotateCcw, Square, X,
} from '@lucide/vue'
import type { QueueItem } from '../stores/queue'
import { formatBytes } from '../lib/format'
import { useDownload } from '../composables/useDownload'

const props = defineProps<{ item: QueueItem; selected: boolean }>()
const emit = defineEmits<{ select: []; cancel: []; retry: []; remove: [] }>()
const { t } = useI18n()
const { downloadFile, downloadArchive } = useDownload()

const percent = computed(() => {
  const p = props.item.progress
  if (!p || !p.total) return 0
  return Math.round((p.done / p.total) * 100)
})

const statusIcon = computed(() => {
  switch (props.item.status) {
    case 'done': return { icon: CircleCheck, cls: 'text-success' }
    case 'error':
    case 'invalid': return { icon: CircleAlert, cls: 'text-danger' }
    case 'cancelled': return { icon: CircleSlash, cls: 'text-faint' }
    case 'needsPassword': return { icon: Lock, cls: 'text-warning' }
    case 'uploading':
    case 'inspecting':
    case 'converting': return { icon: LoaderCircle, cls: 'text-accent animate-spin' }
    default: return null
  }
})

const meta = computed(() => {
  const parts: string[] = []
  if (props.item.format) parts.push(props.item.format.toUpperCase())
  if (props.item.size) parts.push(formatBytes(props.item.size))
  if (props.item.pages) parts.push(t('common.pages', props.item.pages))
  return parts.join(' · ')
})

const output = computed(() => (props.item.status === 'done' ? props.item.report?.outputs[0]?.name : undefined))
const many = computed(() => (props.item.report?.outputs.length ?? 0) > 1)
const active = computed(() => ['uploading', 'converting'].includes(props.item.status) && !!props.item.progress)

function download() {
  const { jobId } = props.item
  if (!jobId || !output.value) return
  void (many.value ? downloadArchive([jobId]) : downloadFile(jobId, output.value))
}
const canCancel = computed(() => ['converting', 'queued'].includes(props.item.status))
const canRetry = computed(() => ['error', 'cancelled'].includes(props.item.status))
</script>

<template>
  <div
    role="option"
    :aria-selected="selected"
    :data-status="item.status"
    class="group relative flex h-[52px] cursor-default items-center gap-3 rounded-md px-3 transition-colors"
    :class="selected ? 'bg-active' : 'hover:bg-hover'"
    @click="emit('select')"
  >
    <component :is="item.inputs.length > 1 ? Images : FileText" :size="18" class="shrink-0 text-muted" aria-hidden="true" />
    <div class="min-w-0 flex-1">
      <div class="flex items-center gap-2">
        <span class="truncate font-medium text-fg" :title="item.inputs.map((i) => i.name).join('\n')">{{ item.name }}</span>
      </div>
      <div class="flex items-center gap-2 text-[12px] text-faint">
        <span class="truncate">{{ meta }}</span>
        <span v-if="active && item.progress" class="shrink-0 text-accent">
          {{ t(`stages.${item.progress.stage}`) }} {{ item.status === 'uploading' ? `${percent}%` : item.progress.total > 1 ? `${item.progress.done}/${item.progress.total}` : '' }}
        </span>
        <span
          v-else
          class="shrink-0"
          :class="{
            'text-danger': item.status === 'error' || item.status === 'invalid',
            'text-success': item.status === 'done',
            'text-warning': item.status === 'needsPassword',
          }"
        >{{ t(`queue.status.${item.status}`) }}</span>
        <button
          v-if="output"
          type="button"
          class="flex min-w-0 cursor-pointer items-center gap-1 text-accent hover:underline"
          :title="output"
          :aria-label="many ? t('outputs.downloadZip') : t('outputs.download', { name: output })"
          @click.stop="download"
        >
          <span class="truncate">{{ many ? t('outputs.files', item.report!.outputs.length) : output }}</span>
          <Download :size="12" class="shrink-0" aria-hidden="true" />
        </button>
      </div>
    </div>
    <component :is="statusIcon.icon" v-if="statusIcon" :size="16" :class="statusIcon.cls" aria-hidden="true" />
    <div class="flex items-center gap-0.5 opacity-0 group-hover:opacity-100 group-focus-within:opacity-100" :class="selected && 'opacity-100'">
      <button v-if="canCancel" type="button" class="icon-btn" :aria-label="t('common.cancel')" :title="t('common.cancel')" @click.stop="emit('cancel')">
        <Square :size="14" />
      </button>
      <button v-if="canRetry" type="button" class="icon-btn" :aria-label="t('common.retry')" :title="t('common.retry')" @click.stop="emit('retry')">
        <RotateCcw :size="14" />
      </button>
      <button v-if="!canCancel" type="button" class="icon-btn" :aria-label="t('common.remove')" :title="t('common.remove')" @click.stop="emit('remove')">
        <X :size="14" />
      </button>
    </div>
    <div
      v-if="active"
      class="absolute inset-x-3 bottom-1 h-0.5 overflow-hidden rounded bg-elevated"
      role="progressbar"
      :aria-valuenow="percent"
      aria-valuemin="0"
      aria-valuemax="100"
      :aria-label="item.name"
    >
      <div class="h-full bg-accent transition-[width]" :style="{ width: `${percent}%` }" />
    </div>
  </div>
</template>

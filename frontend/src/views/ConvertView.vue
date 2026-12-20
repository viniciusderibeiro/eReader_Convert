<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { Eraser, Play, Square } from '@lucide/vue'
import DropZone from '../components/DropZone.vue'
import QueueList from '../components/QueueList.vue'
import ItemPanel from '../components/ItemPanel.vue'
import PreviewPane from '../components/PreviewPane.vue'
import OptionsPanel from '../components/OptionsPanel.vue'
import StateMessage from '../components/StateMessage.vue'
import { useQueueStore } from '../stores/queue'

defineProps<{ dragging: boolean }>()
const emit = defineEmits<{ pick: [] }>()
const queue = useQueueStore()
const { t } = useI18n()
</script>

<template>
  <div class="flex min-w-0 flex-1">
    <main class="flex min-w-0 flex-1 flex-col">
      <header class="flex h-10 shrink-0 items-center gap-2 border-b border-line px-4">
        <h1 class="section-title flex-1">{{ t('queue.title') }} <span v-if="queue.counts.total" class="ml-1 normal-case tracking-normal text-faint">({{ queue.counts.total }})</span></h1>
        <button type="button" class="btn btn-ghost" :disabled="!queue.counts.done && !queue.counts.error && !queue.items.some((i) => ['cancelled', 'skipped'].includes(i.status))" @click="queue.clearFinished()">
          <Eraser :size="14" /> {{ t('queue.clearFinished') }}
        </button>
        <button v-if="queue.running" type="button" class="btn btn-danger" @click="queue.cancelAll()">
          <Square :size="14" /> {{ t('queue.cancelAll') }}
        </button>
        <button type="button" class="btn btn-primary" :disabled="!queue.canConvert || queue.running" :title="`${t('queue.convertAll')} (Ctrl+Enter)`" @click="queue.convertAll()">
          <Play :size="14" /> {{ t('queue.convertAll') }}
        </button>
      </header>

      <div v-if="!queue.items.length" class="flex-1 p-4">
        <DropZone :active="dragging" @pick="emit('pick')" />
      </div>
      <template v-else>
        <div class="px-4 pt-3"><DropZone compact :active="dragging" @pick="emit('pick')" /></div>
        <p v-if="queue.ignored" class="px-4 pt-2 text-[12px] text-warning" role="status">{{ t('import.unsupported', queue.ignored) }}</p>
        <div class="flex min-h-0 flex-1 flex-col">
          <div class="h-[38%] min-h-[120px] shrink-0 pt-2">
            <QueueList v-if="queue.items.length" />
            <StateMessage v-else :title="t('queue.empty')" :hint="t('queue.emptyHint')" compact />
          </div>
          <div class="flex min-h-0 flex-1 flex-col border-t border-line">
            <ItemPanel v-if="queue.selected && (queue.selected.error || queue.selected.report || queue.selected.inputs.length > 1 || queue.selected.status === 'needsPassword')" :item="queue.selected" />
            <PreviewPane />
          </div>
        </div>
      </template>
    </main>
    <OptionsPanel />
  </div>
</template>

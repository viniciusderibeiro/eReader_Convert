<script setup lang="ts">
import { computed, ref } from 'vue'
import { useVirtualizer } from '@tanstack/vue-virtual'
import { useI18n } from 'vue-i18n'
import QueueRow from './QueueRow.vue'
import { useQueueStore } from '../stores/queue'

const queue = useQueueStore()
const { t } = useI18n()
const scroller = ref<HTMLElement | null>(null)

// Lista virtualizada: apenas as linhas visíveis são renderizadas (filas longas).
const virtualizer = useVirtualizer(
  computed(() => ({
    count: queue.items.length,
    getScrollElement: () => scroller.value,
    estimateSize: () => 54,
    overscan: 8,
  })),
)
const rows = computed(() => virtualizer.value.getVirtualItems())
const totalSize = computed(() => virtualizer.value.getTotalSize())

function onKey(e: KeyboardEvent) {
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
    e.preventDefault()
    queue.selectRelative(e.key === 'ArrowDown' ? 1 : -1)
    const idx = queue.items.findIndex((i) => i.id === queue.selectedId)
    if (idx >= 0) virtualizer.value.scrollToIndex(idx)
  } else if (e.key === 'Delete' && queue.selectedId) {
    queue.remove(queue.selectedId)
  }
}
</script>

<template>
  <div
    ref="scroller"
    class="h-full overflow-auto px-2"
    role="listbox"
    tabindex="0"
    :aria-label="t('queue.title')"
    :aria-activedescendant="queue.selectedId ?? undefined"
    @keydown="onKey"
  >
    <div class="relative w-full" :style="{ height: `${totalSize}px` }">
      <div
        v-for="row in rows"
        :id="queue.items[row.index]?.id"
        :key="queue.items[row.index]?.id ?? row.index"
        class="absolute left-0 top-0 w-full py-[1px]"
        :style="{ transform: `translateY(${row.start}px)` }"
      >
        <QueueRow
          v-if="queue.items[row.index]"
          :item="queue.items[row.index]!"
          :selected="queue.items[row.index]!.id === queue.selectedId"
          @select="queue.select(queue.items[row.index]!.id)"
          @cancel="queue.cancel(queue.items[row.index]!.id)"
          @retry="queue.retry(queue.items[row.index]!.id)"
          @remove="queue.remove(queue.items[row.index]!.id)"
        />
      </div>
    </div>
  </div>
</template>

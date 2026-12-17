<script setup lang="ts">
import { History, RefreshCcw, Settings, Command } from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import { useUiStore, type View } from '../stores/ui'
import { useQueueStore } from '../stores/queue'

const { t } = useI18n()
const ui = useUiStore()
const queue = useQueueStore()

const items: { view: View; icon: typeof History; label: string; shortcut: string }[] = [
  { view: 'convert', icon: RefreshCcw, label: 'nav.convert', shortcut: 'Ctrl+1' },
  { view: 'history', icon: History, label: 'nav.history', shortcut: 'Ctrl+2' },
  { view: 'settings', icon: Settings, label: 'nav.settings', shortcut: 'Ctrl+,' },
]
</script>

<template>
  <nav class="flex w-12 shrink-0 flex-col items-center gap-1 border-r border-line bg-surface py-2" :aria-label="t('app.name')">
    <button
      v-for="item in items"
      :key="item.view"
      type="button"
      class="icon-btn relative size-9"
      :class="ui.view === item.view && 'bg-active text-fg'"
      :aria-current="ui.view === item.view ? 'page' : undefined"
      :aria-label="t(item.label)"
      :title="`${t(item.label)} (${item.shortcut})`"
      @click="ui.go(item.view)"
    >
      <component :is="item.icon" :size="18" aria-hidden="true" />
      <span
        v-if="item.view === 'convert' && queue.counts.active"
        class="absolute right-1 top-1 size-2 rounded-full bg-accent"
        aria-hidden="true"
      />
    </button>
    <div class="flex-1" />
    <button
      type="button"
      class="icon-btn size-9"
      :aria-label="t('nav.palette')"
      :title="`${t('nav.palette')} (Ctrl+P)`"
      @click="ui.paletteOpen = true"
    >
      <Command :size="18" aria-hidden="true" />
    </button>
  </nav>
</template>

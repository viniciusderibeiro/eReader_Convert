<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import Sidebar from './components/Sidebar.vue'
import CommandPalette, { type PaletteCommand } from './components/CommandPalette.vue'
import StateMessage from './components/StateMessage.vue'
import ConvertView from './views/ConvertView.vue'
import HistoryView from './views/HistoryView.vue'
import SettingsView from './views/SettingsView.vue'
import { useSettingsStore } from './stores/settings'
import { useQueueStore } from './stores/queue'
import { useUiStore } from './stores/ui'
import { pickFiles, pickFolder } from './lib/dialogs'
import type { Format } from './lib/types'

const { t } = useI18n()
const settings = useSettingsStore()
const queue = useQueueStore()
const ui = useUiStore()
const dragging = ref(false)
let unlistenDrop: (() => void) | undefined

async function addFiles() {
  try {
    const paths = await pickFiles(t('import.dialogFilter'))
    if (paths.length) {
      ui.go('convert')
      await queue.addPaths(paths)
    }
  } catch (e) {
    ui.notify(String(e), 'error')
  }
}

async function chooseOutput() {
  const dir = await pickFolder()
  if (dir) settings.settings.outputDir = dir
}

const commands = computed<PaletteCommand[]>(() => [
  { id: 'add', label: t('palette.commands.addFiles'), shortcut: 'Ctrl+O', run: addFiles },
  { id: 'convert', label: t('palette.commands.convertAll'), shortcut: 'Ctrl+Enter', disabled: !queue.canConvert || queue.running, run: () => queue.convertAll() },
  { id: 'cancel', label: t('palette.commands.cancelAll'), disabled: !queue.running, run: () => queue.cancelAll() },
  { id: 'clear', label: t('palette.commands.clearFinished'), run: () => queue.clearFinished() },
  { id: 'output', label: t('palette.commands.chooseOutput'), run: chooseOutput },
  { id: 'go-convert', label: t('palette.commands.goConvert'), shortcut: 'Ctrl+1', run: () => ui.go('convert') },
  { id: 'go-history', label: t('palette.commands.goHistory'), shortcut: 'Ctrl+2', run: () => ui.go('history') },
  { id: 'go-settings', label: t('palette.commands.goSettings'), shortcut: 'Ctrl+,', run: () => ui.go('settings') },
  { id: 'theme-dark', label: t('palette.commands.themeDark'), run: () => settings.setTheme('dark') },
  { id: 'theme-light', label: t('palette.commands.themeLight'), run: () => settings.setTheme('light') },
  { id: 'theme-system', label: t('palette.commands.themeSystem'), run: () => settings.setTheme('system') },
  ...settings.allowedFormats.map((f: Format) => ({
    id: `target-${f}`,
    label: t('palette.commands.targetFormat', { format: t(`formats.${f}`) }),
    run: () => settings.setTarget(f),
  })),
])

function onKeydown(e: KeyboardEvent) {
  const mod = e.ctrlKey || e.metaKey
  if (!mod) return
  const key = e.key.toLowerCase()
  if (key === 'p' || (e.shiftKey && key === 'p')) {
    e.preventDefault()
    ui.paletteOpen = !ui.paletteOpen
  } else if (key === 'o') {
    e.preventDefault()
    void addFiles()
  } else if (key === 'enter') {
    e.preventDefault()
    if (queue.canConvert) void queue.convertAll()
  } else if (key === '1') {
    e.preventDefault()
    ui.go('convert')
  } else if (key === '2') {
    e.preventDefault()
    ui.go('history')
  } else if (key === ',') {
    e.preventDefault()
    ui.go('settings')
  }
}

onMounted(async () => {
  window.addEventListener('keydown', onKeydown)
  await settings.load()
  // Arrastar e soltar nativo: o Tauri entrega apenas os caminhos dos arquivos.
  try {
    const { getCurrentWebview } = await import('@tauri-apps/api/webview')
    unlistenDrop = await getCurrentWebview().onDragDropEvent((event) => {
      const p = event.payload
      if (p.type === 'enter' || p.type === 'over') dragging.value = true
      else if (p.type === 'leave') dragging.value = false
      else if (p.type === 'drop') {
        dragging.value = false
        ui.go('convert')
        void queue.addPaths(p.paths)
      }
    })
  } catch {
    // Fora do Tauri (ex.: testes), não há arrastar e soltar nativo.
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  unlistenDrop?.()
})
</script>

<template>
  <div class="flex h-full">
    <Sidebar />
    <StateMessage v-if="!settings.loaded" kind="loading" :title="t('common.loading')" />
    <template v-else>
      <ConvertView v-if="ui.view === 'convert'" :dragging="dragging" @pick="addFiles" />
      <HistoryView v-else-if="ui.view === 'history'" />
      <SettingsView v-else />
    </template>
    <CommandPalette v-model:open="ui.paletteOpen" :commands="commands" />
    <div
      v-if="ui.toast"
      class="fixed bottom-4 right-4 z-40 rounded-md border border-line-strong bg-surface px-3 py-2"
      :class="{ 'text-success': ui.toast.kind === 'success', 'text-danger': ui.toast.kind === 'error' }"
      :style="{ boxShadow: 'var(--shadow)' }"
      role="status"
      aria-live="polite"
    >
      {{ ui.toast.text }}
    </div>
  </div>
</template>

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
import { useUiStore, type View } from './stores/ui'
import { ALL_FORMATS, type Format } from './lib/types'

const { t } = useI18n()
const settings = useSettingsStore()
const queue = useQueueStore()
const ui = useUiStore()
const dragging = ref(false)
const picker = ref<HTMLInputElement | null>(null)
const accept = ALL_FORMATS.map((f) => `.${f}`).join(',')

function addFiles() {
  picker.value?.click()
}

function receive(files: FileList | null | undefined) {
  if (!files?.length) return
  ui.go('convert')
  void queue.addFiles(Array.from(files))
}

function onPicked(e: Event) {
  const input = e.target as HTMLInputElement
  receive(input.files)
  // Permite escolher o mesmo arquivo de novo depois de removê-lo da fila.
  input.value = ''
}

const commands = computed<PaletteCommand[]>(() => [
  { id: 'add', label: t('palette.commands.addFiles'), shortcut: 'Ctrl+O', run: addFiles },
  { id: 'convert', label: t('palette.commands.convertAll'), shortcut: 'Ctrl+Enter', disabled: !queue.canConvert || queue.running, run: () => queue.convertAll() },
  { id: 'cancel', label: t('palette.commands.cancelAll'), disabled: !queue.running, run: () => queue.cancelAll() },
  { id: 'clear', label: t('palette.commands.clearFinished'), run: () => queue.clearFinished() },
  { id: 'go-convert', label: t('palette.commands.goConvert'), shortcut: 'Alt+1', run: () => ui.go('convert') },
  { id: 'go-history', label: t('palette.commands.goHistory'), shortcut: 'Alt+2', run: () => ui.go('history') },
  { id: 'go-settings', label: t('palette.commands.goSettings'), shortcut: 'Alt+3', run: () => ui.go('settings') },
  { id: 'theme-dark', label: t('palette.commands.themeDark'), run: () => settings.setTheme('dark') },
  { id: 'theme-light', label: t('palette.commands.themeLight'), run: () => settings.setTheme('light') },
  { id: 'theme-system', label: t('palette.commands.themeSystem'), run: () => settings.setTheme('system') },
  ...settings.allowedFormats.map((f: Format) => ({
    id: `target-${f}`,
    label: t('palette.commands.targetFormat', { format: t(`formats.${f}`) }),
    run: () => settings.setTarget(f),
  })),
])

const VIEWS: View[] = ['convert', 'history', 'settings']

function onKeydown(e: KeyboardEvent) {
  // Ctrl+número troca de aba no navegador e não pode ser usado pela página. `code` ignora o
  // caractere que Alt produz em alguns teclados.
  const view = VIEWS[Number(/^Digit([1-3])$/.exec(e.code)?.[1]) - 1]
  if (e.altKey && !e.ctrlKey && !e.metaKey && view) {
    e.preventDefault()
    ui.go(view)
    return
  }
  if (!e.ctrlKey && !e.metaKey) return
  const key = e.key.toLowerCase()
  if (key === 'p') {
    e.preventDefault()
    ui.paletteOpen = !ui.paletteOpen
  } else if (key === 'o') {
    e.preventDefault()
    addFiles()
  } else if (key === 'enter') {
    e.preventDefault()
    if (queue.canConvert) void queue.convertAll()
  }
}

// Soltar um arquivo em qualquer ponto da janela; sem `preventDefault`, o navegador o abriria.
function onDrag(e: DragEvent) {
  if (!e.dataTransfer?.types.includes('Files')) return
  e.preventDefault()
  if (e.type === 'drop') receive(e.dataTransfer.files)
  // `dragleave` também ocorre entre elementos; só sem `relatedTarget` o arquivo saiu da janela.
  dragging.value = e.type === 'dragover' || (e.type === 'dragleave' && e.relatedTarget !== null)
}

/** Fechar a página cancela a conversão e perde a fila: o navegador pede confirmação. */
function onBeforeUnload(e: BeforeUnloadEvent) {
  if (queue.counts.active) e.preventDefault()
}

const DRAG_EVENTS = ['dragover', 'dragleave', 'drop'] as const

onMounted(async () => {
  window.addEventListener('keydown', onKeydown)
  window.addEventListener('beforeunload', onBeforeUnload)
  DRAG_EVENTS.forEach((name) => window.addEventListener(name, onDrag))
  await settings.load()
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  window.removeEventListener('beforeunload', onBeforeUnload)
  DRAG_EVENTS.forEach((name) => window.removeEventListener(name, onDrag))
})
</script>

<template>
  <div class="flex h-full">
    <input ref="picker" type="file" multiple class="hidden" :accept="accept" :aria-label="t('import.choose')" @change="onPicked" />
    <Sidebar />
    <StateMessage v-if="!settings.loaded" class="flex-1" kind="loading" :title="t('common.loading')" />
    <StateMessage v-else-if="!settings.profiles.length" class="flex-1" kind="error" :title="t('common.startError')" :hint="settings.loadError ?? undefined">
      <button type="button" class="btn btn-primary" @click="settings.load()">{{ t('common.retry') }}</button>
    </StateMessage>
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

<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Search } from '@lucide/vue'

export interface PaletteCommand {
  id: string
  label: string
  shortcut?: string
  disabled?: boolean
  run: () => void
}

const props = defineProps<{ commands: PaletteCommand[] }>()
const open = defineModel<boolean>('open', { required: true })
const { t } = useI18n()

const query = ref('')
const active = ref(0)
const input = ref<HTMLInputElement | null>(null)
let previousFocus: HTMLElement | null = null

function normalize(s: string) {
  return s.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase()
}

// Busca aproximada: todas as palavras digitadas precisam aparecer no rótulo.
const results = computed(() => {
  const words = normalize(query.value).split(/\s+/).filter(Boolean)
  return props.commands.filter((c) => !c.disabled && words.every((w) => normalize(c.label).includes(w)))
})

watch(open, async (v) => {
  if (v) {
    previousFocus = document.activeElement as HTMLElement | null
    query.value = ''
    active.value = 0
    await nextTick()
    input.value?.focus()
  } else {
    previousFocus?.focus?.()
  }
})
watch(query, () => (active.value = 0))

function run(cmd: PaletteCommand | undefined) {
  if (!cmd) return
  open.value = false
  cmd.run()
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'ArrowDown') {
    e.preventDefault()
    active.value = Math.min(results.value.length - 1, active.value + 1)
  } else if (e.key === 'ArrowUp') {
    e.preventDefault()
    active.value = Math.max(0, active.value - 1)
  } else if (e.key === 'Enter') {
    e.preventDefault()
    run(results.value[active.value])
  } else if (e.key === 'Escape') {
    e.preventDefault()
    open.value = false
  } else if (e.key === 'Tab') {
    e.preventDefault()
  }
}
</script>

<template>
  <div v-if="open" class="fixed inset-0 z-50 flex items-start justify-center bg-black/40 pt-[12vh]" @mousedown.self="open = false">
    <div
      role="dialog"
      aria-modal="true"
      :aria-label="t('nav.palette')"
      class="w-[560px] max-w-[92vw] overflow-hidden rounded-lg border border-line-strong bg-surface"
      :style="{ boxShadow: 'var(--shadow)' }"
      @keydown="onKey"
    >
      <div class="flex items-center gap-2 border-b border-line px-3">
        <Search :size="15" class="text-faint" aria-hidden="true" />
        <input
          ref="input"
          v-model="query"
          class="h-11 flex-1 bg-transparent text-[14px] text-fg outline-none placeholder:text-faint"
          :placeholder="t('palette.placeholder')"
          role="combobox"
          aria-expanded="true"
          aria-controls="palette-list"
          :aria-activedescendant="results[active] ? `cmd-${results[active]!.id}` : undefined"
        />
      </div>
      <ul id="palette-list" role="listbox" class="max-h-[50vh] overflow-auto p-1">
        <li
          v-for="(c, i) in results"
          :id="`cmd-${c.id}`"
          :key="c.id"
          role="option"
          :aria-selected="i === active"
          class="flex h-8 cursor-default items-center justify-between rounded px-2.5"
          :class="i === active ? 'bg-active text-fg' : 'text-muted'"
          @mousemove="active = i"
          @click="run(c)"
        >
          <span>{{ c.label }}</span>
          <kbd v-if="c.shortcut" class="text-[11px] text-faint">{{ c.shortcut }}</kbd>
        </li>
        <li v-if="!results.length" class="px-2.5 py-3 text-center text-faint">{{ t('palette.empty') }}</li>
      </ul>
    </div>
  </div>
</template>

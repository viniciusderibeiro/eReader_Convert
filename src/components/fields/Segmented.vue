<script setup lang="ts" generic="T extends string">
defineProps<{
  options: { value: T; label: string; title?: string; disabled?: boolean }[]
  label: string
  columns?: number
}>()
const model = defineModel<T>({ required: true })

function onKey(e: KeyboardEvent, options: { value: T; disabled?: boolean }[]) {
  const enabled = options.filter((o) => !o.disabled)
  const idx = enabled.findIndex((o) => o.value === model.value)
  const delta = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0
  if (!delta || !enabled.length) return
  e.preventDefault()
  const next = enabled[(idx + delta + enabled.length) % enabled.length]
  if (next) model.value = next.value
}
</script>

<template>
  <div class="flex flex-col gap-1">
    <span class="field-label">{{ label }}</span>
    <div
      role="radiogroup"
      :aria-label="label"
      class="gap-0.5 rounded-md bg-elevated p-0.5"
      :class="columns ? 'grid' : 'flex'"
      :style="columns ? { gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` } : undefined"
      @keydown="onKey($event, options)"
    >
      <button
        v-for="o in options"
        :key="o.value"
        type="button"
        role="radio"
        :aria-checked="model === o.value"
        :tabindex="model === o.value ? 0 : -1"
        :disabled="o.disabled"
        :title="o.title"
        class="flex-1 min-w-0 h-6 px-2 rounded text-[12px] truncate transition-colors disabled:opacity-40"
        :class="model === o.value ? 'bg-active text-fg font-medium shadow-sm' : 'text-muted hover:text-fg'"
        @click="model = o.value"
      >
        {{ o.label }}
      </button>
    </div>
  </div>
</template>

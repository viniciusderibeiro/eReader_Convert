<script setup lang="ts">
defineProps<{ label: string; hint?: string; disabled?: boolean }>()
const model = defineModel<boolean>({ required: true })
</script>

<template>
  <label class="flex items-start justify-between gap-3 cursor-pointer" :class="disabled && 'opacity-50 pointer-events-none'">
    <span class="flex flex-col">
      <span class="text-[13px] text-fg">{{ label }}</span>
      <span v-if="hint" class="text-[12px] text-faint">{{ hint }}</span>
    </span>
    <button
      type="button"
      role="switch"
      :aria-checked="model"
      :aria-label="label"
      :disabled="disabled"
      class="relative mt-0.5 h-[18px] w-8 shrink-0 rounded-full transition-colors"
      :class="model ? 'bg-accent' : 'bg-active'"
      @click="model = !model"
    >
      <span
        class="absolute top-[2px] left-[2px] size-[14px] rounded-full bg-white shadow transition-transform"
        :class="model && 'translate-x-[14px]'"
      />
    </button>
  </label>
</template>

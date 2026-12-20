<script setup lang="ts">
import { computed, useId } from 'vue'

const props = withDefaults(
  defineProps<{ label: string; min: number; max: number; step?: number; unit?: string; disabled?: boolean; digits?: number }>(),
  { step: 1, unit: '', disabled: false, digits: 0 },
)
const model = defineModel<number>({ required: true })
const id = useId()
const shown = computed(() =>
  model.value.toLocaleString('pt-BR', { minimumFractionDigits: props.digits, maximumFractionDigits: props.digits }),
)
</script>

<template>
  <div class="flex flex-col gap-1" :class="disabled && 'opacity-50'">
    <div class="flex items-center justify-between">
      <label :for="id" class="field-label">{{ label }}</label>
      <span class="text-[12px] tabular-nums text-fg">{{ shown }}{{ unit }}</span>
    </div>
    <input
      :id="id"
      v-model.number="model"
      type="range"
      class="w-full h-4"
      :min="min"
      :max="max"
      :step="step"
      :disabled="disabled"
    />
  </div>
</template>

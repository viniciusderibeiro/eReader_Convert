<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { FilePlus2 } from '@lucide/vue'

defineProps<{ compact?: boolean; active?: boolean }>()
const emit = defineEmits<{ pick: [] }>()
const { t } = useI18n()
</script>

<template>
  <div
    class="flex items-center justify-center rounded-lg border border-dashed transition-colors"
    :class="[
      active ? 'border-accent bg-accent-soft' : 'border-line-strong',
      compact ? 'h-12 gap-3 px-4' : 'h-full min-h-48 flex-col gap-3 p-8',
    ]"
  >
    <FilePlus2 :size="compact ? 18 : 32" :class="active ? 'text-accent' : 'text-faint'" aria-hidden="true" />
    <div :class="compact ? 'flex items-center gap-2' : 'text-center'">
      <p class="font-medium text-fg">{{ active ? t('import.dropping') : t('import.title') }}</p>
      <p v-if="!compact" class="text-muted">{{ t('import.subtitle') }}</p>
    </div>
    <button type="button" class="btn" :class="!compact && 'btn-primary mt-1'" @click="emit('pick')">
      {{ t('import.choose') }} <kbd class="text-[11px] opacity-70">Ctrl+O</kbd>
    </button>
  </div>
</template>

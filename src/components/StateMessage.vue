<script setup lang="ts">
import { computed } from 'vue'
import { CircleAlert, CircleCheck, Inbox, LoaderCircle } from '@lucide/vue'

const props = withDefaults(
  defineProps<{
    kind?: 'empty' | 'loading' | 'error' | 'success'
    title: string
    hint?: string
    compact?: boolean
  }>(),
  { kind: 'empty', hint: undefined, compact: false },
)

const icon = computed(
  () => ({ empty: Inbox, loading: LoaderCircle, error: CircleAlert, success: CircleCheck })[props.kind],
)
const tone = computed(
  () =>
    ({ empty: 'text-faint', loading: 'text-accent', error: 'text-danger', success: 'text-success' })[
      props.kind
    ],
)
</script>

<template>
  <div
    class="flex flex-col items-center justify-center text-center gap-2 select-none"
    :class="compact ? 'py-4' : 'py-10 px-6 h-full'"
    :role="kind === 'error' ? 'alert' : 'status'"
    :aria-busy="kind === 'loading'"
  >
    <component :is="icon" :class="[tone, kind === 'loading' && 'animate-spin']" :size="compact ? 20 : 28" aria-hidden="true" />
    <p class="text-fg font-medium">{{ title }}</p>
    <p v-if="hint" class="text-muted max-w-sm">{{ hint }}</p>
    <div v-if="$slots.default" class="mt-2"><slot /></div>
  </div>
</template>

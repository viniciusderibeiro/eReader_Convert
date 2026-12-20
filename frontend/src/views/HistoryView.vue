<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useVirtualizer } from '@tanstack/vue-virtual'
import { Trash2 } from '@lucide/vue'
import StateMessage from '../components/StateMessage.vue'
import { useHistoryStore } from '../stores/history'
import { basename, formatBytes } from '../lib/format'
import { errorMessage } from '../i18n'
import { useOutputFile } from '../composables/useOutputFile'

const history = useHistoryStore()
const { t } = useI18n()
const { openFile, showInFolder } = useOutputFile()
const scroller = ref<HTMLElement | null>(null)
const confirming = ref(false)

onMounted(() => history.load())

const virtualizer = useVirtualizer(
  computed(() => ({
    count: history.filtered.length,
    getScrollElement: () => scroller.value,
    estimateSize: () => 76,
    overscan: 6,
  })),
)

const dateFmt = new Intl.DateTimeFormat('pt-BR', { dateStyle: 'short', timeStyle: 'short' })
const statusClass: Record<string, string> = {
  success: 'text-success',
  error: 'text-danger',
  cancelled: 'text-faint',
  skipped: 'text-faint',
}

async function clear() {
  await history.clear()
  confirming.value = false
}
</script>

<template>
  <main class="flex min-w-0 flex-1 flex-col">
    <header class="flex h-10 shrink-0 items-center gap-2 border-b border-line px-4">
      <h1 class="section-title flex-1">{{ t('history.title') }}</h1>
      <input v-model="history.filter" class="input w-56" :placeholder="t('history.search')" :aria-label="t('history.search')" />
      <template v-if="confirming">
        <span class="text-[12px] text-muted">{{ t('history.clearConfirm') }}</span>
        <button type="button" class="btn btn-danger" @click="clear">{{ t('common.confirm') }}</button>
        <button type="button" class="btn btn-ghost" @click="confirming = false">{{ t('common.cancel') }}</button>
      </template>
      <button v-else type="button" class="btn btn-ghost" :disabled="!history.entries.length" @click="confirming = true">
        <Trash2 :size="14" /> {{ t('history.clear') }}
      </button>
    </header>
    <StateMessage v-if="history.loading && !history.entries.length" kind="loading" :title="t('common.loading')" />
    <StateMessage v-else-if="history.error" kind="error" :title="errorMessage('internal')" :hint="history.error" />
    <StateMessage v-else-if="!history.filtered.length" :title="t('history.empty')" :hint="t('history.emptyHint')" />
    <div v-else ref="scroller" class="min-h-0 flex-1 overflow-auto px-4 py-2">
      <ul class="relative w-full" :style="{ height: `${virtualizer.getTotalSize()}px` }">
        <li
          v-for="row in virtualizer.getVirtualItems()"
          :key="history.filtered[row.index]?.id ?? row.index"
          class="absolute left-0 top-0 w-full py-0.5"
          :style="{ transform: `translateY(${row.start}px)` }"
        >
          <article v-if="history.filtered[row.index]" class="flex h-[72px] flex-col justify-center gap-0.5 rounded-md px-3 hover:bg-hover">
            <template v-for="e in [history.filtered[row.index]!]" :key="e.id">
              <div class="flex items-center gap-2">
                <span class="truncate font-medium text-fg" :title="e.sources.map((s) => s.path).join('\n')">
                  {{ e.sources.map((s) => basename(s.path)).join(', ') }}
                </span>
                <span class="shrink-0 text-faint">→ {{ e.target.toUpperCase() }}</span>
                <span class="flex-1" />
                <span class="shrink-0 text-[12px]" :class="statusClass[e.status]">{{ t(`history.status.${e.status}`) }}</span>
                <span class="shrink-0 text-[12px] tabular-nums text-faint">{{ dateFmt.format(new Date(e.date)) }}</span>
              </div>
              <div class="truncate text-[12px] text-muted">
                <template v-if="e.outputs.length">
                  <button
                    v-if="e.outputs.length === 1"
                    type="button"
                    class="cursor-pointer text-accent hover:underline"
                    :title="e.outputs[0]!.path"
                    :aria-label="t('outputs.open', { name: basename(e.outputs[0]!.path) })"
                    @click="openFile(e.outputs[0]!.path)"
                  >{{ basename(e.outputs[0]!.path) }}</button>
                  <button
                    v-else
                    type="button"
                    class="cursor-pointer text-accent hover:underline"
                    :title="t('outputs.showInFolder')"
                    @click="showInFolder(e.outputs[0]!.path)"
                  >{{ e.outputs.length }} arquivos</button>
                  · {{ formatBytes(e.outputs.reduce((s, o) => s + o.bytes, 0)) }}
                  · {{ t('common.pages', e.pages) }}
                  · {{ t('history.elapsed', { s: (e.elapsedMs / 1000).toLocaleString('pt-BR', { maximumFractionDigits: 1 }) }) }}
                </template>
                <template v-else-if="e.error">{{ errorMessage(e.error.code) }} {{ e.error.message }}</template>
              </div>
              <div v-if="e.outputs[0]" class="truncate font-mono text-[11px] text-faint" :title="e.outputs.map((o) => `${basename(o.path)}  ${o.sha256}`).join('\n')">
                {{ t('history.hash') }} {{ e.outputs[0].sha256 }}
              </div>
            </template>
          </article>
        </li>
      </ul>
    </div>
  </main>
</template>

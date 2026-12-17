import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { api } from '../lib/api'
import { basename } from '../lib/format'
import type { HistoryEntry } from '../lib/types'
import { toCommandError } from '../lib/types'

export const useHistoryStore = defineStore('history', () => {
  const entries = ref<HistoryEntry[]>([])
  const loading = ref(false)
  const error = ref<string | null>(null)
  const filter = ref('')

  const filtered = computed(() => {
    const q = filter.value.trim().toLowerCase()
    if (!q) return entries.value
    return entries.value.filter((e) =>
      [...e.sources, ...e.outputs].some((o) => basename(o.path).toLowerCase().includes(q)),
    )
  })

  async function load() {
    loading.value = true
    try {
      entries.value = await api.listHistory()
      error.value = null
    } catch (e) {
      error.value = toCommandError(e).message
    } finally {
      loading.value = false
    }
  }

  async function clear() {
    await api.clearHistory()
    entries.value = []
  }

  return { entries, filtered, loading, error, filter, load, clear }
})

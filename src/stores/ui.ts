import { defineStore } from 'pinia'
import { ref } from 'vue'

export type View = 'convert' | 'history' | 'settings'

export const useUiStore = defineStore('ui', () => {
  const view = ref<View>('convert')
  const paletteOpen = ref(false)
  const toast = ref<{ kind: 'info' | 'success' | 'error'; text: string } | null>(null)
  let toastTimer: ReturnType<typeof setTimeout> | undefined

  function go(v: View) {
    view.value = v
  }

  function notify(text: string, kind: 'info' | 'success' | 'error' = 'info') {
    toast.value = { kind, text }
    clearTimeout(toastTimer)
    toastTimer = setTimeout(() => (toast.value = null), 3500)
  }

  return { view, paletteOpen, toast, go, notify }
})

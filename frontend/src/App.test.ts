import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('./lib/api', () => ({
  api: {
    getSettings: async () => defaultSettings(),
    listProfiles: async () => ({ version: 1, profiles: [profile] }),
    listPresets: async () => [],
    listHistory: async () => [],
    appInfo: async () => null,
    planWarnings: async () => [],
  },
}))
let drop: (e: { payload: { type: string; paths?: string[] } }) => void = () => {}
vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: () => ({ onDragDropEvent: async (cb: typeof drop) => ((drop = cb), () => {}) }),
}))

import App from './App.vue'
import { defaultSettings } from './stores/settings'
import { useQueueStore } from './stores/queue'
import { useUiStore } from './stores/ui'
import { freshPinia, mountApp, profile, queueItem } from './test/helpers'

describe('App', () => {
  beforeEach(freshPinia)

  it('adds dropped files and handles the keyboard shortcuts', async () => {
    const queue = useQueueStore()
    const ui = useUiStore()
    const addPaths = vi.spyOn(queue, 'addPaths').mockResolvedValue()
    const convertAll = vi.spyOn(queue, 'convertAll').mockResolvedValue()
    const w = mountApp(App)
    await vi.waitFor(() => expect(w.text()).toContain('Solte arquivos aqui'))

    window.dispatchEvent(new KeyboardEvent('keydown', { key: '2', ctrlKey: true }))
    expect(ui.view).toBe('history')
    await vi.waitFor(() => {
      drop({ payload: { type: 'drop', paths: ['/a.pdf'] } })
      expect(addPaths).toHaveBeenCalledWith(['/a.pdf'])
    })
    expect(ui.view).toBe('convert')

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true }))
    expect(convertAll).not.toHaveBeenCalled()
    queue.items = [queueItem()]
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true }))
    expect(convertAll).toHaveBeenCalledOnce()
    w.unmount()
  })
})

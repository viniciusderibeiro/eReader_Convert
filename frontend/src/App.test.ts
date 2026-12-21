import { beforeEach, describe, expect, it, vi } from 'vitest'

const listProfiles = vi.hoisted(() => vi.fn())
vi.mock('./lib/api', () => ({
  api: {
    getSettings: async () => defaultSettings(),
    listProfiles,
    listPresets: async () => [],
    listHistory: async () => [],
    appInfo: async () => null,
    planWarnings: async () => [],
  },
}))

import App from './App.vue'
import { defaultSettings } from './stores/settings'
import { useQueueStore } from './stores/queue'
import { useUiStore } from './stores/ui'
import { freshPinia, mountApp, profile, queueItem } from './test/helpers'

/** O jsdom não tem DragEvent com dataTransfer. */
function drag(type: string, files: File[], relatedTarget: EventTarget | null = null) {
  const e = new Event(type, { bubbles: true, cancelable: true })
  Object.assign(e, { dataTransfer: { types: ['Files'], files }, relatedTarget })
  window.dispatchEvent(e)
  return e
}

const key = (init: KeyboardEventInit) => window.dispatchEvent(new KeyboardEvent('keydown', { cancelable: true, ...init }))

describe('App', () => {
  beforeEach(() => {
    freshPinia()
    listProfiles.mockReset()
    listProfiles.mockResolvedValue({ version: 1, profiles: [profile] })
  })

  it('adds dropped and picked files', async () => {
    const ui = useUiStore()
    const addFiles = vi.spyOn(useQueueStore(), 'addFiles').mockResolvedValue()
    const w = mountApp(App)
    await vi.waitFor(() => expect(w.text()).toContain('Solte arquivos aqui'))
    const file = new File(['x'], 'a.pdf')

    expect(drag('dragover', []).defaultPrevented).toBe(true)
    await vi.waitFor(() => expect(w.text()).toContain('Solte para adicionar'))
    drag('dragleave', [])
    await vi.waitFor(() => expect(w.text()).toContain('Solte arquivos aqui'))
    ui.go('history')
    expect(drag('drop', [file]).defaultPrevented).toBe(true)
    expect(addFiles).toHaveBeenLastCalledWith([file])
    expect(ui.view).toBe('convert')

    const input = w.get<HTMLInputElement>('input[type=file]')
    expect(input.attributes('accept')).toContain('.xtch')
    Object.defineProperty(input.element, 'files', { value: [file, file] })
    await input.trigger('change')
    expect(addFiles).toHaveBeenLastCalledWith([file, file])
    w.unmount()
  })

  it('handles the keyboard shortcuts', async () => {
    const queue = useQueueStore()
    const ui = useUiStore()
    const convertAll = vi.spyOn(queue, 'convertAll').mockResolvedValue()
    const w = mountApp(App)
    await vi.waitFor(() => expect(w.text()).toContain('Solte arquivos aqui'))

    key({ code: 'Digit2', key: '2', altKey: true })
    expect(ui.view).toBe('history')
    key({ code: 'Digit1', key: '1', ctrlKey: true })
    expect(ui.view).toBe('history')

    key({ key: 'Enter', ctrlKey: true })
    expect(convertAll).not.toHaveBeenCalled()
    queue.items = [queueItem()]
    key({ key: 'Enter', ctrlKey: true })
    expect(convertAll).toHaveBeenCalledOnce()
    w.unmount()
  })

  it('asks before closing the page during a conversion', async () => {
    const queue = useQueueStore()
    const w = mountApp(App)
    const leave = () => {
      const e = new Event('beforeunload', { cancelable: true })
      window.dispatchEvent(e)
      return e.defaultPrevented
    }
    expect(leave()).toBe(false)
    queue.items = [queueItem({ status: 'converting' })]
    expect(leave()).toBe(true)
    w.unmount()
  })

  it('explains when the server is stopped and tries again', async () => {
    listProfiles.mockRejectedValueOnce({ code: 'offline', message: '' })
    const w = mountApp(App)
    await vi.waitFor(() => expect(w.get('[role=alert]').text()).toContain('Sem conexão com o servidor'))
    await w.findAll('button').find((b) => b.text() === 'Tentar de novo')!.trigger('click')
    await vi.waitFor(() => expect(w.text()).toContain('Solte arquivos aqui'))
    w.unmount()
  })
})

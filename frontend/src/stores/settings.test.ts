import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

const api = vi.hoisted(() => ({ getSettings: vi.fn(), listProfiles: vi.fn(), listPresets: vi.fn(), appInfo: vi.fn(), saveSettings: vi.fn() }))
vi.mock('../lib/api', () => ({ api }))
import { applyTheme, defaultSettings, useSettingsStore } from './settings'

describe('settings store', () => {
  beforeEach(() => setActivePinia(createPinia()))

  it('applies explicit themes on the root element', () => {
    const el = document.createElement('html')
    applyTheme('light', el)
    expect(el.dataset.theme).toBe('light')
    applyTheme('dark', el)
    expect(el.dataset.theme).toBe('dark')
  })

  it('saves each change once, without looping on the saved copy', async () => {
    vi.useFakeTimers()
    api.getSettings.mockResolvedValue(defaultSettings())
    api.listProfiles.mockResolvedValue({ version: 1, profiles: [] })
    api.listPresets.mockResolvedValue([])
    api.appInfo.mockResolvedValue(null)
    // Como o backend: devolve uma cópia nova, com os valores corrigidos.
    api.saveSettings.mockImplementation(async (v) => {
      const copy = JSON.parse(JSON.stringify(v))
      copy.options.image.contrast = Math.min(100, copy.options.image.contrast)
      return copy
    })
    const s = useSettingsStore()
    await s.load()
    await vi.advanceTimersByTimeAsync(5000)
    api.saveSettings.mockClear()

    s.settings.options.image.contrast = 30
    await vi.advanceTimersByTimeAsync(5000)
    expect(api.saveSettings).toHaveBeenCalledTimes(1)

    s.settings.options.image.contrast = 500
    await vi.advanceTimersByTimeAsync(5000)
    expect(s.settings.options.image.contrast).toBe(100)
    expect(api.saveSettings.mock.calls.length).toBeLessThanOrEqual(3)
    vi.useRealTimers()
  })

  it('writes one version at a time and does not drop a save made meanwhile', async () => {
    const s = useSettingsStore()
    let finish = () => {}
    api.saveSettings.mockReset()
    api.saveSettings.mockImplementationOnce((v) => new Promise((r) => (finish = () => r(v)))).mockImplementation(async (v) => v)
    const first = s.save()
    s.settings.historyLimit = 300
    const second = s.save()
    await Promise.resolve()
    expect(api.saveSettings).toHaveBeenCalledTimes(1)
    finish()
    expect(await Promise.all([first, second])).toEqual([true, true])
    expect(api.saveSettings).toHaveBeenCalledTimes(2)
    expect(api.saveSettings.mock.calls[1]![0].historyLimit).toBe(300)
  })

  it('switching profile keeps the target only if the device accepts it', () => {
    const s = useSettingsStore()
    s.profiles = [
      { id: 'a', name: 'A', width: 480, height: 800, ppi: 217, formats: ['xtc', 'xtch'], defaultFormat: 'xtch', confirmed: true },
      { id: 'b', name: 'B', width: 600, height: 800, ppi: 200, formats: ['pdf', 'epub'], defaultFormat: 'pdf', confirmed: true },
    ]
    s.settings.options.target = 'xtc'
    s.setProfile('b')
    expect(s.settings.options.target).toBe('pdf')
    expect(s.allowedFormats).toEqual(['pdf', 'epub'])
  })
})

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'

vi.mock('../lib/api', () => ({ api: {} }))
import { applyTheme, useSettingsStore } from './settings'

describe('settings store', () => {
  beforeEach(() => setActivePinia(createPinia()))

  it('applies explicit themes on the root element', () => {
    const el = document.createElement('html')
    applyTheme('light', el)
    expect(el.dataset.theme).toBe('light')
    applyTheme('dark', el)
    expect(el.dataset.theme).toBe('dark')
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

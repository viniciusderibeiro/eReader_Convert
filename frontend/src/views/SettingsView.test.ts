import { beforeEach, describe, expect, it, vi } from 'vitest'

const saveSettings = vi.fn(async (s: unknown) => s)
vi.mock('../lib/api', () => ({ api: { saveSettings: (s: unknown) => saveSettings(s) } }))

import SettingsView from './SettingsView.vue'
import { useSettingsStore } from '../stores/settings'
import { useUiStore } from '../stores/ui'
import { freshPinia, mountApp } from '../test/helpers'

describe('SettingsView', () => {
  beforeEach(freshPinia)

  it('keeps values within the limits when saving', async () => {
    const store = useSettingsStore()
    store.loaded = true
    const w = mountApp(SettingsView)
    await w.get('input[max="2000"]').setValue('9999')
    await w.findAll('button').find((b) => b.text() === 'Salvar')!.trigger('click')
    await vi.waitFor(() => expect(useUiStore().toast?.text).toBe('Configurações salvas'))
    expect(saveSettings).toHaveBeenCalledWith(expect.objectContaining({ historyLimit: 2000 }))
  })

  it('shows the reason instead of a confirmation when saving fails', async () => {
    const store = useSettingsStore()
    store.loaded = true
    const w = mountApp(SettingsView)
    saveSettings.mockRejectedValueOnce({ code: 'io', message: 'disco cheio' })
    await w.findAll('button').find((b) => b.text() === 'Salvar')!.trigger('click')
    await vi.waitFor(() => expect(w.find('[role="alert"]').exists()).toBe(true))
    expect(useUiStore().toast).toBeNull()
  })
})

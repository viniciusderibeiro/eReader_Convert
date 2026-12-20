import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('../lib/api', () => ({ api: {} }))
import Sidebar from './Sidebar.vue'
import { useUiStore } from '../stores/ui'
import { freshPinia, mountApp } from '../test/helpers'

describe('Sidebar', () => {
  beforeEach(freshPinia)

  it('navigates, marks the current view and opens the palette', async () => {
    const ui = useUiStore()
    const w = mountApp(Sidebar)
    await w.get('[aria-label="Histórico"]').trigger('click')
    expect(ui.view).toBe('history')
    expect(w.get('[aria-current=page]').attributes('aria-label')).toBe('Histórico')
    await w.get('[aria-label="Paleta de comandos"]').trigger('click')
    expect(ui.paletteOpen).toBe(true)
  })
})

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useUiStore } from './ui'
import { freshPinia } from '../test/helpers'

describe('ui store', () => {
  beforeEach(() => {
    freshPinia()
    vi.useFakeTimers()
  })
  afterEach(() => vi.useRealTimers())

  it('restarts the timer when a new notification replaces the previous one', () => {
    const ui = useUiStore()
    ui.notify('um')
    vi.advanceTimersByTime(3000)
    ui.notify('dois', 'error')
    vi.advanceTimersByTime(3000)
    expect(ui.toast).toEqual({ kind: 'error', text: 'dois' })
    vi.advanceTimersByTime(500)
    expect(ui.toast).toBeNull()
  })
})

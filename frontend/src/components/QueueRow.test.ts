import { beforeEach, describe, expect, it, vi } from 'vitest'

const openOutput = vi.fn<(path: string) => Promise<boolean>>(async () => true)
vi.mock('../lib/api', () => ({ api: { openOutput: (p: string) => openOutput(p) } }))

import QueueRow from './QueueRow.vue'
import { freshPinia, mountApp, queueItem, report } from '../test/helpers'

describe('QueueRow', () => {
  beforeEach(freshPinia)

  it('opens the converted file without selecting the row', async () => {
    const item = queueItem({ status: 'done', report: report('/s/livro.xtch') })
    const w = mountApp(QueueRow, { item, selected: false })
    await w.get('[aria-label="Abrir livro.xtch"]').trigger('click')
    expect(openOutput).toHaveBeenCalledWith('/s/livro.xtch')
    expect(w.emitted('select')).toBeUndefined()
  })

  it('has no link before the conversion ends', () => {
    const w = mountApp(QueueRow, { item: queueItem(), selected: false })
    expect(w.find('[aria-label^="Abrir"]').exists()).toBe(false)
    expect(w.text()).toContain('PDF · 1,0 KB · 3 páginas')
  })

  it('shows progress and offers cancel while converting', async () => {
    const item = queueItem({ status: 'converting', progress: { stage: 'rendering', done: 1, total: 4 } })
    const w = mountApp(QueueRow, { item, selected: true })
    expect(w.get('[role=progressbar]').attributes('aria-valuenow')).toBe('25')
    expect(w.find('[aria-label="Remover"]').exists()).toBe(false)
    await w.get('[aria-label="Cancelar"]').trigger('click')
    expect(w.emitted('cancel')).toHaveLength(1)
  })

  it('offers retry after an error', async () => {
    const w = mountApp(QueueRow, { item: queueItem({ status: 'error' }), selected: false })
    await w.get('[aria-label="Tentar de novo"]').trigger('click')
    expect(w.emitted('retry')).toHaveLength(1)
  })
})

import { beforeEach, describe, expect, it, vi } from 'vitest'

const listHistory = vi.fn()
const clearHistory = vi.fn(async () => {})
const openOutput = vi.fn<(path: string) => Promise<boolean>>(async () => true)
const revealOutput = vi.fn<(path: string) => Promise<void>>(async () => {})
vi.mock('../lib/api', () => ({
  api: {
    listHistory: () => listHistory(),
    clearHistory: () => clearHistory(),
    openOutput: (p: string) => openOutput(p),
    revealOutput: (p: string) => revealOutput(p),
  },
}))

import HistoryView from './HistoryView.vue'
import { fakeLayout, freshPinia, historyEntry, mountApp } from '../test/helpers'

describe('HistoryView', () => {
  beforeEach(() => {
    freshPinia()
    fakeLayout()
  })

  it('opens a past conversion, or its folder when there are many files', async () => {
    const many = ['/b/p_001.bmp', '/b/p_002.bmp'].map((path) => ({ path, sha256: 'x', bytes: 1 }))
    listHistory.mockResolvedValue([historyEntry(), historyEntry({ id: 'h2', outputs: many })])
    const w = mountApp(HistoryView)
    await vi.waitFor(() => expect(w.findAll('article')).toHaveLength(2))
    await w.get('[aria-label="Abrir livro.xtch"]').trigger('click')
    expect(openOutput).toHaveBeenCalledWith('/b/livro.xtch')
    await w.findAll('button').find((b) => b.text() === '2 arquivos')!.trigger('click')
    expect(revealOutput).toHaveBeenCalledWith('/b/p_001.bmp')
  })

  it('clears only after confirmation', async () => {
    listHistory.mockResolvedValue([historyEntry()])
    const w = mountApp(HistoryView)
    await vi.waitFor(() => expect(w.findAll('article')).toHaveLength(1))
    await w.findAll('button').find((b) => b.text() === 'Limpar histórico')!.trigger('click')
    expect(clearHistory).not.toHaveBeenCalled()
    await w.findAll('button').find((b) => b.text() === 'Confirmar')!.trigger('click')
    await vi.waitFor(() => expect(w.text()).toContain('Nenhuma conversão registrada'))
    expect(clearHistory).toHaveBeenCalledOnce()
  })
})

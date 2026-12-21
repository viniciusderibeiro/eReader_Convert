import { beforeEach, describe, expect, it, vi } from 'vitest'

const listHistory = vi.fn()
const clearHistory = vi.fn(async () => {})
vi.mock('../lib/api', () => ({ api: { listHistory: () => listHistory(), clearHistory: () => clearHistory() } }))
const download = vi.hoisted(() => ({ downloadFile: vi.fn(), downloadArchive: vi.fn() }))
vi.mock('../composables/useDownload', () => ({ useDownload: () => download }))

import HistoryView from './HistoryView.vue'
import { fakeLayout, freshPinia, historyEntry, mountApp } from '../test/helpers'

describe('HistoryView', () => {
  beforeEach(() => {
    freshPinia()
    fakeLayout()
  })

  it('downloads a past conversion, or a ZIP when there are many files', async () => {
    const many = ['p_001.bmp', 'p_002.bmp'].map((name) => ({ name, sha256: 'x', bytes: 1 }))
    listHistory.mockResolvedValue([historyEntry(), historyEntry({ id: 'h2', outputs: many })])
    const w = mountApp(HistoryView)
    await vi.waitFor(() => expect(w.findAll('article')).toHaveLength(2))
    await w.get('[aria-label="Baixar livro.xtch"]').trigger('click')
    expect(download.downloadFile).toHaveBeenCalledWith('h1', 'livro.xtch')
    await w.findAll('button').find((b) => b.text() === '2 arquivos')!.trigger('click')
    expect(download.downloadArchive).toHaveBeenCalledWith(['h2'])
  })

  it('has no link when the files were already deleted', async () => {
    listHistory.mockResolvedValue([historyEntry({ available: false })])
    const w = mountApp(HistoryView)
    await vi.waitFor(() => expect(w.text()).toContain('livro.xtch (apagado do servidor)'))
    expect(w.find('[aria-label^="Baixar"]').exists()).toBe(false)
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

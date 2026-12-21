import { beforeEach, describe, expect, it, vi } from 'vitest'

const listHistory = vi.fn()
const clearHistory = vi.fn()
vi.mock('../lib/api', () => ({ api: { listHistory: () => listHistory(), clearHistory: () => clearHistory() } }))

import { useHistoryStore } from './history'
import { freshPinia, historyEntry } from '../test/helpers'

describe('history store', () => {
  beforeEach(() => {
    freshPinia()
    listHistory.mockReset()
    listHistory.mockResolvedValue([
      historyEntry(),
      historyEntry({ id: 'h2', sources: [{ name: 'outro.txt', sha256: '', bytes: 1 }], outputs: [] }),
    ])
  })

  it('filters by source or output file name', async () => {
    const h = useHistoryStore()
    await h.load()
    h.filter = ' LIVRO '
    expect(h.filtered.map((e) => e.id)).toEqual(['h1'])
    h.filter = ''
    expect(h.filtered).toHaveLength(2)
  })

  it('exposes load errors and clears the entries', async () => {
    const h = useHistoryStore()
    await h.load()
    await h.clear()
    expect(clearHistory).toHaveBeenCalled()
    expect(h.entries).toEqual([])
    listHistory.mockRejectedValue({ code: 'io', message: 'disco' })
    await h.load()
    expect(h.error).toBe('Erro de leitura ou gravação. disco')
    expect(h.loading).toBe(false)
  })
})

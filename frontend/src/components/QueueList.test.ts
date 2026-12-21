import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('../lib/api', () => ({ api: { deleteFile: async () => {} } }))
import QueueList from './QueueList.vue'
import { useQueueStore } from '../stores/queue'
import { fakeLayout, freshPinia, mountApp, queueItem } from '../test/helpers'

describe('QueueList', () => {
  beforeEach(() => {
    freshPinia()
    fakeLayout()
  })

  it('draws only the visible rows of a long queue', async () => {
    const q = useQueueStore()
    q.items = Array.from({ length: 500 }, (_, i) => queueItem({ id: `i${i}`, name: `${i}.pdf` }))
    const w = mountApp(QueueList)
    await vi.waitFor(() => expect(w.findAll('[role=option]').length).toBeGreaterThan(0))
    expect(w.findAll('[role=option]').length).toBeLessThan(40)
  })

  it('moves the selection with the arrows and removes with Delete', async () => {
    const q = useQueueStore()
    q.items = [queueItem({ id: 'a' }), queueItem({ id: 'b' })]
    q.select('a')
    const w = mountApp(QueueList)
    await w.get('[role=listbox]').trigger('keydown', { key: 'ArrowDown' })
    expect(q.selectedId).toBe('b')
    await w.get('[role=listbox]').trigger('keydown', { key: 'Delete' })
    expect(q.items.map((i) => i.id)).toEqual(['a'])
  })
})

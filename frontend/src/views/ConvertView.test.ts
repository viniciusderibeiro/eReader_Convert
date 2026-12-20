import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('../lib/api', () => ({ api: { planWarnings: async () => [], previewPage: () => new Promise(() => {}) } }))
import ConvertView from './ConvertView.vue'
import { useQueueStore } from '../stores/queue'
import { freshPinia, mountApp, queueItem } from '../test/helpers'

describe('ConvertView', () => {
  beforeEach(freshPinia)

  const convertButton = (w: ReturnType<typeof mountApp>) => w.findAll('button').find((b) => b.text() === 'Converter tudo')!

  it('starts with the import area and nothing to convert', async () => {
    const w = mountApp(ConvertView, { dragging: false })
    expect(convertButton(w).attributes('disabled')).toBeDefined()
    await w.findAll('button').find((b) => b.text().includes('Selecionar arquivos'))!.trigger('click')
    expect(w.emitted('pick')).toHaveLength(1)
  })

  it('converts the ready files', async () => {
    const q = useQueueStore()
    q.items = [queueItem()]
    const convertAll = vi.spyOn(q, 'convertAll').mockResolvedValue()
    const w = mountApp(ConvertView, { dragging: false })
    await convertButton(w).trigger('click')
    expect(convertAll).toHaveBeenCalledOnce()
  })
})

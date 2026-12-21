import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('../lib/api', () => ({ api: { planWarnings: async () => [], previewPage: () => new Promise(() => {}) } }))
const download = vi.hoisted(() => ({ downloadFile: vi.fn(), downloadArchive: vi.fn() }))
vi.mock('../composables/useDownload', () => ({ useDownload: () => download }))
import ConvertView from './ConvertView.vue'
import { useQueueStore } from '../stores/queue'
import { freshPinia, mountApp, queueItem, report } from '../test/helpers'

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

  it('downloads a single result directly and several as a ZIP', async () => {
    const q = useQueueStore()
    q.items = [queueItem({ status: 'done', jobId: 'j1', report: report('a.xtch') })]
    const w = mountApp(ConvertView, { dragging: false })
    const button = w.findAll('button').find((b) => b.text() === 'Baixar tudo')!
    await button.trigger('click')
    expect(download.downloadFile).toHaveBeenCalledWith('j1', 'a.xtch')
    q.items.push(queueItem({ id: 'item-2', status: 'done', jobId: 'j2', report: report('b.xtch') }))
    await button.trigger('click')
    expect(download.downloadArchive).toHaveBeenCalledWith(['j1', 'j2'])
  })
})

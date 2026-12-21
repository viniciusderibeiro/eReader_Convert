import { beforeEach, describe, expect, it, vi } from 'vitest'

const download = vi.hoisted(() => ({ downloadFile: vi.fn(), downloadArchive: vi.fn() }))
vi.mock('../composables/useDownload', () => ({ useDownload: () => download }))

import QueueRow from './QueueRow.vue'
import { freshPinia, mountApp, queueItem, report } from '../test/helpers'

describe('QueueRow', () => {
  beforeEach(freshPinia)

  it('downloads the converted file without selecting the row', async () => {
    const item = queueItem({ status: 'done', jobId: 'j1', report: report('livro.xtch') })
    const w = mountApp(QueueRow, { item, selected: false })
    await w.get('[aria-label="Baixar livro.xtch"]').trigger('click')
    expect(download.downloadFile).toHaveBeenCalledWith('j1', 'livro.xtch')
    expect(w.emitted('select')).toBeUndefined()
  })

  it('downloads many files as one archive', async () => {
    const item = queueItem({ status: 'done', jobId: 'j1', report: report('p1.bmp', 'p2.bmp') })
    const w = mountApp(QueueRow, { item, selected: false })
    expect(w.text()).toContain('2 arquivos')
    await w.get('[aria-label="Baixar ZIP"]').trigger('click')
    expect(download.downloadArchive).toHaveBeenCalledWith(['j1'])
  })

  it('shows the upload percentage', () => {
    const item = queueItem({ status: 'uploading', progress: { stage: 'uploading', done: 512, total: 1024 } })
    const w = mountApp(QueueRow, { item, selected: false })
    expect(w.text()).toContain('Enviando 50%')
    expect(w.find('[aria-label="Remover"]').exists()).toBe(true)
  })

  it('has no link before the conversion ends', () => {
    const w = mountApp(QueueRow, { item: queueItem(), selected: false })
    expect(w.find('[aria-label^="Baixar"]').exists()).toBe(false)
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

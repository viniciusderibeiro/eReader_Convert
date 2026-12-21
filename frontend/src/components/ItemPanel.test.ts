import { beforeEach, describe, expect, it, vi } from 'vitest'

const download = vi.hoisted(() => ({ downloadFile: vi.fn(), downloadArchive: vi.fn() }))
vi.mock('../composables/useDownload', () => ({ useDownload: () => download }))

import ItemPanel from './ItemPanel.vue'
import { useQueueStore } from '../stores/queue'
import { freshPinia, inputFile, mountApp, queueItem, report } from '../test/helpers'

describe('ItemPanel', () => {
  beforeEach(freshPinia)

  it('downloads one file or all of them', async () => {
    const item = queueItem({ status: 'done', jobId: 'j1', report: report('a_001.bmp', 'a_002.bmp') })
    const w = mountApp(ItemPanel, { item })
    await w.get('[aria-label="Baixar a_002.bmp"]').trigger('click')
    expect(download.downloadFile).toHaveBeenCalledWith('j1', 'a_002.bmp')
    await w.findAll('button').find((b) => b.text() === 'Baixar ZIP')!.trigger('click')
    expect(download.downloadArchive).toHaveBeenCalledWith(['j1'])
  })

  it('limits the list to five files', () => {
    const names = Array.from({ length: 8 }, (_, i) => `p${i}.bmp`)
    const w = mountApp(ItemPanel, { item: queueItem({ status: 'done', jobId: 'j1', report: report(...names) }) })
    expect(w.findAll('[aria-label^="Baixar p"]')).toHaveLength(5)
    expect(w.text()).toContain('+3')
  })

  it('submits the PDF password and clears the field', async () => {
    const unlock = vi.spyOn(useQueueStore(), 'unlock').mockResolvedValue()
    const w = mountApp(ItemPanel, { item: queueItem({ status: 'needsPassword' }) })
    await w.get('input[type=password]').setValue('senha')
    await w.get('form').trigger('submit')
    expect(unlock).toHaveBeenCalledWith('item-1', 'senha')
    await vi.waitFor(() => expect(w.get<HTMLInputElement>('input').element.value).toBe(''))
  })

  it('shows the translated error with the technical detail', () => {
    const w = mountApp(ItemPanel, { item: queueItem({ status: 'error', error: { code: 'corrupt', message: 'xref' } }) })
    expect(w.get('[role=alert]').text()).toBe('Arquivo corrompido ou inválido.xref')
  })

  it('reorders combined BMPs', async () => {
    const move = vi.spyOn(useQueueStore(), 'moveInput')
    const w = mountApp(ItemPanel, { item: queueItem({ inputs: [inputFile('1.bmp'), inputFile('2.bmp')] }) })
    await w.findAll('[aria-label="Mover para baixo"]')[0]!.trigger('click')
    expect(move).toHaveBeenCalledWith('item-1', 0, 1)
  })
})

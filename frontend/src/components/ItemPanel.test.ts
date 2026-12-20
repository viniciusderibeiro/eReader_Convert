import { beforeEach, describe, expect, it, vi } from 'vitest'

const openOutput = vi.fn<(path: string) => Promise<boolean>>(async () => true)
const revealOutput = vi.fn<(path: string) => Promise<void>>(async () => {})
vi.mock('../lib/api', () => ({
  api: { openOutput: (p: string) => openOutput(p), revealOutput: (p: string) => revealOutput(p) },
}))

import ItemPanel from './ItemPanel.vue'
import { useQueueStore } from '../stores/queue'
import { freshPinia, mountApp, queueItem, report } from '../test/helpers'

describe('ItemPanel', () => {
  beforeEach(freshPinia)

  it('makes every converted file clickable', async () => {
    const item = queueItem({ status: 'done', report: report('/s/a_001.bmp', '/s/a_002.bmp') })
    const w = mountApp(ItemPanel, { item })
    await w.get('[aria-label="Abrir a_002.bmp"]').trigger('click')
    expect(openOutput).toHaveBeenCalledWith('/s/a_002.bmp')
    await w.get('[aria-label="Mostrar na pasta"]').trigger('click')
    expect(revealOutput).toHaveBeenCalledWith('/s/a_001.bmp')
  })

  it('limits the list to five files', () => {
    const paths = Array.from({ length: 8 }, (_, i) => `/s/p${i}.bmp`)
    const w = mountApp(ItemPanel, { item: queueItem({ status: 'done', report: report(...paths) }) })
    expect(w.findAll('[aria-label^="Abrir"]')).toHaveLength(5)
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
    const w = mountApp(ItemPanel, { item: queueItem({ inputs: ['/a/1.bmp', '/a/2.bmp'] }) })
    await w.findAll('[aria-label="Mover para baixo"]')[0]!.trigger('click')
    expect(move).toHaveBeenCalledWith('item-1', 0, 1)
  })
})

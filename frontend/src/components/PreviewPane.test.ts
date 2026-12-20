import { beforeEach, describe, expect, it, vi } from 'vitest'

const previewPage = vi.fn()
vi.mock('../lib/api', () => ({ api: { previewPage: (r: unknown) => previewPage(r) } }))

import PreviewPane from './PreviewPane.vue'
import { useQueueStore } from '../stores/queue'
import { useSettingsStore } from '../stores/settings'
import { freshPinia, mountApp, profile, queueItem } from '../test/helpers'

describe('PreviewPane', () => {
  beforeEach(() => {
    freshPinia()
    previewPage.mockReset()
    previewPage.mockImplementation(async (r: { page: number }) => ({
      page: r.page, pageCount: 3, original: 'AA', simulated: 'BB', width: 480, height: 800,
    }))
    useSettingsStore().profiles = [profile]
  })

  it('asks for a selection when the queue is empty', () => {
    expect(mountApp(PreviewPane).text()).toContain('Selecione um arquivo')
  })

  it('previews the selected file and changes pages', async () => {
    const w = mountApp(PreviewPane)
    const q = useQueueStore()
    q.items = [queueItem()]
    q.select('item-1')
    await vi.waitFor(() => expect(w.text()).toContain('Página 1 de 3'))
    expect(w.findAll('img').map((i) => i.attributes('src'))).toEqual(['data:image/png;base64,AA', 'data:image/png;base64,BB'])
    await w.get('[aria-label="Próxima página"]').trigger('click')
    await vi.waitFor(() => expect(w.text()).toContain('Página 2 de 3'))
  })

  it('keeps the previous page visible and the buttons enabled while generating', async () => {
    const w = mountApp(PreviewPane)
    const q = useQueueStore()
    q.items = [queueItem()]
    q.select('item-1')
    await vi.waitFor(() => expect(w.text()).toContain('Página 1 de 3'))

    const resolvers: (() => void)[] = []
    previewPage.mockClear()
    previewPage.mockImplementation((r: { page: number }) => new Promise((resolve) => {
      resolvers.push(() => resolve({ page: r.page, pageCount: 3, original: `O${r.page}`, simulated: 'BB', width: 480, height: 800 }))
    }))
    const next = w.get('[aria-label="Próxima página"]')
    await next.trigger('click')
    await vi.waitFor(() => expect(previewPage).toHaveBeenCalledTimes(1))
    expect(w.findAll('img')).toHaveLength(2)
    expect(next.attributes('disabled')).toBeUndefined()
    await next.trigger('click')
    expect(w.text()).toContain('Página 3 de 3')

    // Só uma geração por vez; ao terminar, vai direto para a última página pedida.
    await new Promise((r) => setTimeout(r, 20))
    expect(previewPage).toHaveBeenCalledTimes(1)
    resolvers[0]!()
    await vi.waitFor(() => expect(previewPage).toHaveBeenCalledTimes(2))
    resolvers[1]!()
    await vi.waitFor(() => expect(w.find('img').attributes('src')).toContain('O2'))
    expect(w.text()).toContain('Página 3 de 3')
  })

  it('does not generate again when the saved settings come back unchanged', async () => {
    const w = mountApp(PreviewPane)
    const q = useQueueStore()
    const s = useSettingsStore()
    q.items = [queueItem()]
    q.select('item-1')
    await vi.waitFor(() => expect(w.text()).toContain('Página 1 de 3'))
    previewPage.mockClear()
    s.settings = JSON.parse(JSON.stringify(s.settings))
    await new Promise((r) => setTimeout(r, 350))
    expect(previewPage).not.toHaveBeenCalled()
    s.settings.options.image.contrast = 20
    await vi.waitFor(() => expect(previewPage).toHaveBeenCalledTimes(1))
  })

  it('still allows changing pages after one page fails', async () => {
    const w = mountApp(PreviewPane)
    const q = useQueueStore()
    q.items = [queueItem()]
    q.select('item-1')
    await vi.waitFor(() => expect(w.text()).toContain('Página 1 de 3'))
    previewPage.mockRejectedValueOnce({ code: 'pdf_failed', message: 'detalhe' })
    await w.get('[aria-label="Próxima página"]').trigger('click')
    await vi.waitFor(() => expect(w.find('[role=alert]').exists()).toBe(true))
    await w.get('[aria-label="Próxima página"]').trigger('click')
    await vi.waitFor(() => expect(w.findAll('img')).toHaveLength(2))
    expect(w.text()).toContain('Página 3 de 3')
  })

  it('shows the backend error', async () => {
    previewPage.mockRejectedValue({ code: 'pdf_failed', message: 'detalhe' })
    const w = mountApp(PreviewPane)
    const q = useQueueStore()
    q.items = [queueItem()]
    q.select('item-1')
    await vi.waitFor(() => expect(w.get('[role=alert]').text()).toContain('detalhe'))
  })
})

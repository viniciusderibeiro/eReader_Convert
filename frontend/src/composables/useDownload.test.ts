import { beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent } from 'vue'

const api = vi.hoisted(() => ({
  outputUrl: (job: string, name: string) => `/api/outputs/${job}/${name}`,
  createArchive: vi.fn(),
  checkDownload: vi.fn(),
}))
vi.mock('../lib/api', () => ({ api }))

import { useDownload } from './useDownload'
import { useUiStore } from '../stores/ui'
import { freshPinia, mountApp } from '../test/helpers'

function setup() {
  let result!: ReturnType<typeof useDownload>
  mountApp(defineComponent({ setup: () => ((result = useDownload()), () => null) }))
  const clicked: string[] = []
  vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) {
    clicked.push(this.getAttribute('href') ?? '')
  })
  return { ...result, clicked, ui: useUiStore() }
}

describe('useDownload', () => {
  beforeEach(() => {
    freshPinia()
    api.createArchive.mockReset()
    api.checkDownload.mockReset()
  })

  it('hands the address to the browser', async () => {
    const { downloadFile, downloadArchive, clicked, ui } = setup()
    api.createArchive.mockResolvedValue('/api/archives/z/a.zip')
    await downloadFile('j1', 'a.pdf')
    await downloadArchive(['j1', 'j2'])
    expect(clicked).toEqual(['/api/outputs/j1/a.pdf', '/api/archives/z/a.zip'])
    expect(ui.toast).toBeNull()
  })

  it('explains when the file was already deleted', async () => {
    const { downloadFile, downloadArchive, clicked, ui } = setup()
    api.checkDownload.mockRejectedValue({ code: 'expired', message: '' })
    api.createArchive.mockRejectedValue({ code: 'not_found', message: '' })
    await downloadFile('j1', 'a.pdf')
    expect(ui.toast?.text).toContain('já foi apagado')
    ui.toast = null
    await downloadArchive(['j1'])
    expect(ui.toast).toMatchObject({ kind: 'error', text: expect.stringContaining('já foi apagado') })
    expect(clicked).toEqual([])
  })
})

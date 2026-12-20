import { beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent } from 'vue'

const openOutput = vi.fn()
const revealOutput = vi.fn()
vi.mock('../lib/api', () => ({
  api: {
    openOutput: (p: string) => openOutput(p),
    revealOutput: (p: string) => revealOutput(p),
  },
}))

import { useOutputFile } from './useOutputFile'
import { useUiStore } from '../stores/ui'
import { freshPinia, mountApp } from '../test/helpers'

function setup() {
  let result!: ReturnType<typeof useOutputFile>
  mountApp(defineComponent({ setup: () => ((result = useOutputFile()), () => null) }))
  return { ...result, ui: useUiStore() }
}

describe('useOutputFile', () => {
  beforeEach(() => {
    freshPinia()
    openOutput.mockReset()
    revealOutput.mockReset()
  })

  it('opens the file silently when a program handles it', async () => {
    openOutput.mockResolvedValue(true)
    const { openFile, ui } = setup()
    await openFile('/s/a.pdf')
    expect(openOutput).toHaveBeenCalledWith('/s/a.pdf')
    expect(ui.toast).toBeNull()
  })

  it('explains when the file was only shown in its folder', async () => {
    openOutput.mockResolvedValue(false)
    const { openFile, ui } = setup()
    await openFile('/s/a.xtch')
    expect(ui.toast?.text).toContain('mostrado na pasta')
  })

  it('reports a file that was moved or deleted', async () => {
    const gone = { code: 'not_found', message: 'x' }
    openOutput.mockRejectedValue(gone)
    revealOutput.mockRejectedValue(gone)
    const { openFile, showInFolder, ui } = setup()
    await openFile('/s/a.pdf')
    expect(ui.toast).toEqual({ kind: 'error', text: 'Arquivo ou pasta não encontrado.' })
    ui.toast = null
    await showInFolder('/s/a.pdf')
    expect(ui.toast).toMatchObject({ kind: 'error' })
  })
})

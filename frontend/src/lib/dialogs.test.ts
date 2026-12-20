import { beforeEach, describe, expect, it, vi } from 'vitest'

const open = vi.fn()
const save = vi.fn()
vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: (...a: unknown[]) => open(...a),
  save: (...a: unknown[]) => save(...a),
}))

import { pickFiles, pickFolder, pickSaveFile } from './dialogs'

describe('dialogs', () => {
  beforeEach(() => {
    open.mockReset()
    save.mockReset()
  })

  it('normalizes the file picker result to a list', async () => {
    open.mockResolvedValueOnce(null).mockResolvedValueOnce('/a.pdf').mockResolvedValueOnce(['/a.pdf', '/b.pdf'])
    expect(await pickFiles('Docs')).toEqual([])
    expect(await pickFiles('Docs')).toEqual(['/a.pdf'])
    expect(await pickFiles('Docs')).toEqual(['/a.pdf', '/b.pdf'])
  })

  it('opens the folder picker at the suggested folder', async () => {
    open.mockResolvedValueOnce('/saida').mockResolvedValueOnce(null)
    expect(await pickFolder('/a', 'Onde?')).toBe('/saida')
    expect(open).toHaveBeenCalledWith({ directory: true, multiple: false, defaultPath: '/a', title: 'Onde?' })
    expect(await pickFolder()).toBeNull()
  })

  it('filters the save dialog by the target format', async () => {
    save.mockResolvedValue('/s/a.xtc')
    expect(await pickSaveFile('/a/a.xtc', 'xtc', 'Salvar')).toBe('/s/a.xtc')
    expect(save).toHaveBeenCalledWith({ defaultPath: '/a/a.xtc', title: 'Salvar', filters: [{ name: 'XTC', extensions: ['xtc'] }] })
  })
})

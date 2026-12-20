import { beforeEach, describe, expect, it, vi } from 'vitest'

const pickFolder = vi.fn()
const pickSaveFile = vi.fn()
vi.mock('./dialogs', () => ({
  pickFolder: (...a: unknown[]) => pickFolder(...a),
  pickSaveFile: (...a: unknown[]) => pickSaveFile(...a),
}))

import { askDestination, parseSavePath, type DestinationRequest } from './destination'

const base: DestinationRequest = {
  documents: [['C:\\Livros\\a.pdf']],
  target: 'xtch',
  suggestedDir: null,
  conflict: 'rename',
  titles: { file: 'Salvar', folder: 'Pasta' },
}

describe('askDestination', () => {
  beforeEach(() => {
    pickFolder.mockReset()
    pickSaveFile.mockReset()
  })

  it('suggests the source name next to the original for a single document', async () => {
    pickSaveFile.mockResolvedValue('E:\\novo.xtch')
    expect(await askDestination(base)).toEqual({ outputDir: 'E:\\', outputStem: 'novo', conflict: 'overwrite' })
    expect(pickSaveFile).toHaveBeenCalledWith('C:\\Livros\\a.xtch', 'xtch', 'Salvar')
  })

  it('prefers the configured folder and names combined BMPs after their folder', async () => {
    pickSaveFile.mockResolvedValue(null)
    const documents = [['/fotos/album/1.bmp', '/fotos/album/2.bmp']]
    expect(await askDestination({ ...base, documents, suggestedDir: '/saida' })).toBeNull()
    expect(pickSaveFile).toHaveBeenCalledWith('/saida/album.xtch', 'xtch', 'Salvar')
  })

  it('asks for one folder when there are several documents', async () => {
    pickFolder.mockResolvedValue('/saida')
    const documents = [['/a/um.pdf'], ['/a/dois.pdf']]
    expect(await askDestination({ ...base, documents })).toEqual({ outputDir: '/saida', outputStem: null, conflict: 'rename' })
    expect(pickFolder).toHaveBeenCalledWith('/a', 'Pasta')
    expect(pickSaveFile).not.toHaveBeenCalled()
  })

  it('returns null when cancelled or without documents', async () => {
    pickFolder.mockResolvedValue(null)
    expect(await askDestination({ ...base, documents: [['/a/1.pdf'], ['/a/2.pdf']] })).toBeNull()
    expect(await askDestination({ ...base, documents: [] })).toBeNull()
  })
})

describe('parseSavePath', () => {
  it('overwrites only the exact file the system confirmed', () => {
    expect(parseSavePath('/s/livro.XTCH', 'xtch', 'rename')).toEqual({ outputDir: '/s', outputStem: 'livro', conflict: 'overwrite' })
    // Sem a extensão, o sistema perguntou sobre outro nome.
    expect(parseSavePath('/s/livro.v2', 'xtch', 'rename')).toEqual({ outputDir: '/s', outputStem: 'livro.v2', conflict: 'rename' })
    // BMP pode virar nome_001.bmp, que ninguém confirmou.
    expect(parseSavePath('/s/foto.bmp', 'bmp', 'skip')).toEqual({ outputDir: '/s', outputStem: 'foto', conflict: 'skip' })
  })
})

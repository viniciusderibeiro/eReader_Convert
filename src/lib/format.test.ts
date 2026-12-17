import { describe, expect, it } from 'vitest'
import { basename, dirname, formatBytes, formatFromPath, naturalCompare } from './format'

describe('format utils', () => {
  it('formats bytes in pt-BR', () => {
    expect(formatBytes(0)).toBe('0 B')
    expect(formatBytes(1536)).toBe('1,5 KB')
    expect(formatBytes(500 * 1024 * 1024)).toBe('500 MB')
    expect(formatBytes(-1)).toBe('—')
  })

  it('handles Windows and Linux paths', () => {
    expect(basename('C:\\Livros\\a.pdf')).toBe('a.pdf')
    expect(basename('/home/u/b.epub')).toBe('b.epub')
    expect(dirname('C:\\Livros\\a.pdf')).toBe('C:\\Livros')
  })

  it('detects supported extensions only', () => {
    expect(formatFromPath('x.XTCH')).toBe('xtch')
    expect(formatFromPath('x.docx')).toBeNull()
    expect(formatFromPath('sem-extensao')).toBeNull()
  })

  it('sorts naturally', () => {
    expect(['p10.bmp', 'p2.bmp', 'P1.bmp'].sort(naturalCompare)).toEqual(['P1.bmp', 'p2.bmp', 'p10.bmp'])
  })
})

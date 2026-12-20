import { describe, expect, it } from 'vitest'
import { basename, dirname, formatBytes, formatFromPath, joinPath, naturalCompare, plain, stem, uid } from './format'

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

  it('keeps the root separator (files saved directly on a drive or SD card)', () => {
    expect(dirname('E:\\a.pdf')).toBe('E:\\')
    expect(dirname('/a.pdf')).toBe('/')
    expect(joinPath('E:\\', 'a.xtc')).toBe('E:\\a.xtc')
    expect(joinPath('C:\\Livros', 'a.xtc')).toBe('C:\\Livros\\a.xtc')
    expect(joinPath('/home/u', 'a.xtc')).toBe('/home/u/a.xtc')
  })

  it('removes only the last extension', () => {
    expect(stem('/a/livro.v2.pdf')).toBe('livro.v2')
    expect(stem('/a/.oculto')).toBe('.oculto')
    expect(stem('/a/sem')).toBe('sem')
  })

  it('creates unique ids and plain copies', () => {
    expect(uid()).not.toBe(uid())
    const source = { a: [1] }
    const copy = plain(source)
    copy.a.push(2)
    expect(source.a).toEqual([1])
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

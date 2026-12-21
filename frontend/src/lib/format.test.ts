import { describe, expect, it } from 'vitest'
import { formatBytes, formatFromName, naturalCompare, plain, uid, uuid } from './format'

describe('format utils', () => {
  it('formats bytes in pt-BR', () => {
    expect(formatBytes(0)).toBe('0 B')
    expect(formatBytes(1536)).toBe('1,5 KB')
    expect(formatBytes(500 * 1024 * 1024)).toBe('500 MB')
    expect(formatBytes(-1)).toBe('—')
  })

  it('creates unique ids and plain copies', () => {
    expect(uid()).not.toBe(uid())
    expect(uuid()).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/)
    expect(uuid()).not.toBe(uuid())
    const source = { a: [1] }
    const copy = plain(source)
    copy.a.push(2)
    expect(source.a).toEqual([1])
  })

  it('detects supported extensions only', () => {
    expect(formatFromName('x.XTCH')).toBe('xtch')
    expect(formatFromName('x.docx')).toBeNull()
    expect(formatFromName('sem-extensao')).toBeNull()
    expect(formatFromName('pdf')).toBeNull()
  })

  it('sorts naturally', () => {
    expect(['p10.bmp', 'p2.bmp', 'P1.bmp'].sort(naturalCompare)).toEqual(['P1.bmp', 'p2.bmp', 'p10.bmp'])
  })
})

import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { FileInfo, Progress } from '../lib/types'

const api = vi.hoisted(() => ({
  uploadFile: vi.fn(),
  deleteFile: vi.fn(),
  inspectFile: vi.fn(),
  convert: vi.fn(),
  cancelJob: vi.fn(),
}))
vi.mock('../lib/api', () => ({ api }))

import { useQueueStore } from './queue'
import { useSettingsStore } from './settings'
import { fileInfo, freshPinia, profile, report } from '../test/helpers'

const file = (name: string, content = 'x') => new File([content], name, { lastModified: 1 })
const names = (inputs: { name: string }[]) => inputs.map((i) => i.name)

describe('queue store', () => {
  beforeEach(() => {
    freshPinia()
    Object.values(api).forEach((f) => f.mockReset())
    api.uploadFile.mockImplementation(async (f: File) => ({ id: `id-${f.name}`, name: f.name, size: f.size }))
    api.inspectFile.mockImplementation(async (id: string): Promise<FileInfo> => fileInfo({ format: id.endsWith('.bmp') ? 'bmp' : 'pdf' }))
    api.deleteFile.mockResolvedValue(undefined)
    api.cancelJob.mockResolvedValue(undefined)
    api.convert.mockResolvedValue(report('x.xtch'))
    useSettingsStore().profiles = [profile]
  })

  it('uploads supported files, ignores others and avoids duplicates', async () => {
    const q = useQueueStore()
    await q.addFiles([file('livro.pdf'), file('nota.docx'), file('livro.pdf')])
    expect(q.items).toHaveLength(1)
    expect(q.ignored).toBe(1)
    expect(api.uploadFile).toHaveBeenCalledOnce()
    expect(api.inspectFile).toHaveBeenCalledWith('id-livro.pdf', null)
    expect(q.items[0]).toMatchObject({ status: 'ready', pages: 3, id: q.selectedId })
  })

  it('sends the original File, not a reactive proxy', async () => {
    const q = useQueueStore()
    const f = file('livro.pdf')
    await q.addFiles([f])
    expect(api.uploadFile.mock.calls[0]![0]).toBe(f)
  })

  it('reports the upload progress of the whole item', async () => {
    const q = useQueueStore()
    const seen: (Progress | null)[] = []
    api.uploadFile.mockImplementation(async (f: File, onProgress: (n: number) => void) => {
      onProgress(f.size)
      seen.push(q.items[0]!.progress)
      return { id: f.name, name: f.name, size: f.size }
    })
    await q.addFiles([file('p1.bmp', 'ab'), file('p2.bmp', 'abc')])
    expect(seen.map((p) => [p?.done, p?.total])).toEqual([[2, 5], [5, 5]])
    expect(q.items[0]!.progress).toBeNull()
  })

  it('refuses a file over the limit without uploading it', async () => {
    useSettingsStore().settings.limits.maxFileBytes = 2
    const q = useQueueStore()
    await q.addFiles([file('grande.pdf', 'abc')])
    expect(api.uploadFile).not.toHaveBeenCalled()
    expect(q.items[0]).toMatchObject({ status: 'invalid', error: { code: 'limit_exceeded' } })
  })

  it('groups BMPs in natural order and can reorder and split them', async () => {
    const q = useQueueStore()
    await q.addFiles(['p10.bmp', 'p2.bmp', 'p1.bmp'].map((n) => file(n)))
    expect(q.items).toHaveLength(1)
    const { id } = q.items[0]!
    expect(names(q.items[0]!.inputs)).toEqual(['p1.bmp', 'p2.bmp', 'p10.bmp'])
    q.moveInput(id, 0, 1)
    expect(names(q.items[0]!.inputs)).toEqual(['p2.bmp', 'p1.bmp', 'p10.bmp'])
    q.split(id)
    expect(q.items).toHaveLength(3)
    await vi.waitFor(() => expect(q.items.every((i) => i.status === 'ready')).toBe(true))
    expect(api.uploadFile).toHaveBeenCalledTimes(3)
  })

  it('marks password-protected PDFs and unlocks them without a new upload', async () => {
    api.inspectFile.mockResolvedValueOnce(fileInfo({ needsPassword: true, pages: null }))
    const q = useQueueStore()
    await q.addFiles([file('secreto.pdf')])
    expect(q.items[0]!.status).toBe('needsPassword')
    await q.unlock(q.items[0]!.id, 'senha')
    expect(api.inspectFile).toHaveBeenLastCalledWith('id-secreto.pdf', 'senha')
    expect(q.items[0]!.status).toBe('ready')
    expect(api.uploadFile).toHaveBeenCalledOnce()
  })

  it('separates invalid files from failures worth retrying', async () => {
    api.inspectFile.mockRejectedValueOnce({ code: 'corrupt', message: 'PDF inválido' })
    const q = useQueueStore()
    await q.addFiles([file('ruim.pdf')])
    expect(q.items[0]).toMatchObject({ status: 'invalid', error: { code: 'corrupt' } })

    api.uploadFile.mockRejectedValueOnce({ code: 'offline', message: '' })
    await q.addFiles([file('bom.pdf')])
    expect(q.items[1]!.status).toBe('error')
    await q.retry(q.items[1]!.id)
    expect(q.items[1]!.status).toBe('done')
  })

  it('uploads again when the server no longer has the file', async () => {
    const q = useQueueStore()
    await q.addFiles([file('a.pdf')])
    api.convert.mockRejectedValueOnce({ code: 'not_found', message: '' })
    await q.convertAll()
    expect(q.items[0]!.status).toBe('error')
    api.inspectFile.mockRejectedValueOnce({ code: 'not_found', message: '' })
    api.uploadFile.mockResolvedValueOnce({ id: 'novo', name: 'a.pdf', size: 1 })
    await q.retry(q.items[0]!.id)
    expect(q.items[0]!.status).toBe('done')
    expect(api.convert.mock.calls[1]![1]).toMatchObject({ inputs: ['novo'] })
  })

  it('stops the upload and frees the server when an item is removed', async () => {
    let signal: AbortSignal | undefined
    api.uploadFile.mockImplementationOnce((_f: File, _p: unknown, s: AbortSignal) => {
      signal = s
      return new Promise((_, reject) => s.addEventListener('abort', () => reject({ code: 'cancelled', message: '' })))
    })
    const q = useQueueStore()
    const adding = q.addFiles([file('a.pdf')])
    await vi.waitFor(() => expect(signal).toBeDefined())
    q.remove(q.items[0]!.id)
    await adding
    expect(signal!.aborted).toBe(true)

    await q.addFiles([file('b.pdf')])
    q.remove(q.items[0]!.id)
    expect(api.deleteFile).toHaveBeenCalledExactlyOnceWith('id-b.pdf')
  })

  it('converts ready items, reporting progress, and handles cancellation', async () => {
    const q = useQueueStore()
    await q.addFiles([file('um.pdf'), file('dois.pdf')])
    api.convert
      .mockImplementationOnce(async (_id: string, _r: unknown, onProgress: (p: Progress) => void) => {
        onProgress({ stage: 'rendering', done: 1, total: 3 })
        expect(q.items[0]!.progress?.done).toBe(1)
        return report('um.xtch')
      })
      .mockRejectedValueOnce({ code: 'cancelled', message: 'conversão cancelada' })
    await q.convertAll()
    expect(q.items.map((i) => i.status)).toEqual(['done', 'cancelled'])
    const [jobId, request] = api.convert.mock.calls[0]!
    expect(jobId).toBe(q.items[0]!.jobId)
    expect(request).toMatchObject({ inputs: ['id-um.pdf'], options: { target: 'xtch' } })
    q.clearFinished()
    expect(q.items).toHaveLength(0)
    expect(api.deleteFile).toHaveBeenCalledTimes(2)
  })

  it('keeps the options chosen when the conversion was requested', async () => {
    const q = useQueueStore()
    await q.addFiles([file('um.pdf'), file('dois.pdf')])
    api.convert.mockImplementation(async () => {
      useSettingsStore().setTarget('pdf')
      return report('x.xtch')
    })
    await q.convertAll()
    expect(api.convert.mock.calls.map((c) => c[1].options.target)).toEqual(['xtch', 'xtch'])
  })

  it('runs an item retried during another conversion', async () => {
    const q = useQueueStore()
    await q.addFiles([file('um.pdf'), file('dois.pdf')])
    api.convert.mockRejectedValueOnce({ code: 'io', message: 'x' })
    let finish: (v: unknown) => void = () => {}
    api.convert.mockReturnValueOnce(new Promise((r) => (finish = r)))
    const all = q.convertAll()
    await vi.waitFor(() => expect(q.items[1]!.status).toBe('converting'))
    await q.retry(q.items[0]!.id)
    expect(q.items[0]!.status).toBe('queued')
    finish(report('dois.xtch'))
    await all
    expect(q.items.map((i) => i.status)).toEqual(['done', 'done'])
    const ids = api.convert.mock.calls.map((c) => c[0])
    expect(new Set(ids).size).toBe(3)
  })

  it('cancels everything that is still waiting', async () => {
    const q = useQueueStore()
    await q.addFiles([file('um.pdf'), file('dois.pdf')])
    api.convert.mockImplementationOnce(async () => {
      await q.cancelAll()
      throw { code: 'cancelled', message: 'x' }
    })
    await q.convertAll()
    expect(api.cancelJob).toHaveBeenCalledWith(q.items[0]!.jobId)
    expect(api.convert).toHaveBeenCalledOnce()
    expect(q.items.map((i) => i.status)).toEqual(['cancelled', 'cancelled'])
  })
})

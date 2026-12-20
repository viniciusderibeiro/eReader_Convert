import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import type { FileInfo } from '../lib/types'

const inspectFile = vi.fn()
const naturalSort = vi.fn(async (p: string[]) => [...p].sort((a, b) => a.localeCompare(b, undefined, { numeric: true })))
const convert = vi.fn()
const cancelJob = vi.fn(async () => true)

vi.mock('../lib/api', () => ({
  api: {
    inspectFile: (...a: unknown[]) => inspectFile(...a),
    naturalSort: (p: string[]) => naturalSort(p),
    convert: (...a: unknown[]) => convert(...a),
    cancelJob: () => cancelJob(),
  },
}))

const askDestination = vi.fn()
vi.mock('../lib/destination', () => ({ askDestination: (...a: unknown[]) => askDestination(...a) }))

import { useQueueStore } from './queue'
import { useSettingsStore } from './settings'

function info(path: string, extra: Partial<FileInfo> = {}): FileInfo {
  return { path, format: 'pdf', size: 1000, pages: 3, title: null, needsPassword: false, hasText: true, ...extra }
}

describe('queue store', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    inspectFile.mockReset()
    convert.mockReset()
    askDestination.mockReset()
    askDestination.mockResolvedValue({ outputDir: '/saida', outputStem: null, conflict: 'rename' })
    inspectFile.mockImplementation(async (path: string) =>
      info(path, { format: path.endsWith('.bmp') ? 'bmp' : 'pdf' }),
    )
    const s = useSettingsStore()
    s.profiles = [{ id: 'xteink-x4-classic', name: 'X4', width: 480, height: 800, ppi: 217, formats: ['xtc', 'xtch', 'pdf'], defaultFormat: 'xtch', confirmed: true }]
  })

  it('adds supported files, ignores others and avoids duplicates', async () => {
    const q = useQueueStore()
    await q.addPaths(['/a/livro.pdf', '/a/nota.docx', '/a/livro.pdf'])
    expect(q.items).toHaveLength(1)
    expect(q.ignored).toBe(1)
    expect(q.items[0]!.status).toBe('ready')
    expect(q.items[0]!.pages).toBe(3)
    expect(q.selectedId).toBe(q.items[0]!.id)
  })

  it('groups BMPs in natural order and can reorder and split them', async () => {
    const q = useQueueStore()
    await q.addPaths(['/f/p10.bmp', '/f/p2.bmp', '/f/p1.bmp'])
    expect(q.items).toHaveLength(1)
    const item = q.items[0]!
    expect(item.inputs).toEqual(['/f/p1.bmp', '/f/p2.bmp', '/f/p10.bmp'])
    q.moveInput(item.id, 0, 1)
    expect(q.items[0]!.inputs).toEqual(['/f/p2.bmp', '/f/p1.bmp', '/f/p10.bmp'])
    q.split(item.id)
    expect(q.items).toHaveLength(3)
  })

  it('marks password-protected PDFs and unlocks them', async () => {
    inspectFile.mockImplementationOnce(async (p: string) => info(p, { needsPassword: true, pages: null }))
    const q = useQueueStore()
    await q.addPaths(['/a/secreto.pdf'])
    expect(q.items[0]!.status).toBe('needsPassword')
    await q.unlock(q.items[0]!.id, 'senha')
    expect(inspectFile).toHaveBeenLastCalledWith('/a/secreto.pdf', 'senha')
    expect(q.items[0]!.status).toBe('ready')
  })

  it('marks invalid files with the backend error', async () => {
    inspectFile.mockRejectedValueOnce({ code: 'corrupt', message: 'PDF inválido' })
    const q = useQueueStore()
    await q.addPaths(['/a/ruim.pdf'])
    expect(q.items[0]!.status).toBe('invalid')
    expect(q.items[0]!.error?.code).toBe('corrupt')
  })

  it('converts ready items, reporting progress, and handles cancellation', async () => {
    const q = useQueueStore()
    await q.addPaths(['/a/um.pdf', '/a/dois.pdf'])
    convert
      .mockImplementationOnce(async (_id: string, _req: unknown, _p: unknown, onEvent: (e: unknown) => void) => {
        onEvent({ event: 'progress', data: { stage: 'rendering', done: 1, total: 3 } })
        return { outputs: [{ path: '/a/um.xtch', sha256: 'x', bytes: 1 }], skipped: false, warnings: [], pages: 3 }
      })
      .mockRejectedValueOnce({ code: 'cancelled', message: 'conversão cancelada' })
    await q.convertAll()
    expect(q.items.map((i) => i.status)).toEqual(['done', 'cancelled'])
    const req = convert.mock.calls[0]![1] as { inputs: string[]; options: { target: string } }
    expect(req.inputs).toEqual(['/a/um.pdf'])
    expect(req.options.target).toBe('xtch')
    expect(askDestination).toHaveBeenCalledOnce()
    expect(convert.mock.calls[1]![1]).toMatchObject({ outputDir: '/saida', conflict: 'rename' })
    q.clearFinished()
    expect(q.items).toHaveLength(0)
  })

  it('does not convert when the user dismisses the save dialog', async () => {
    askDestination.mockResolvedValue(null)
    const q = useQueueStore()
    await q.addPaths(['/a/um.pdf'])
    await q.convertAll()
    expect(convert).not.toHaveBeenCalled()
    expect(q.items[0]!.status).toBe('ready')
    expect(q.running).toBe(false)
  })

  it('opens a single save dialog even if convert is triggered twice', async () => {
    let answer: (v: unknown) => void = () => {}
    askDestination.mockReturnValue(new Promise((r) => (answer = r)))
    convert.mockResolvedValue({ outputs: [], skipped: false })
    const q = useQueueStore()
    await q.addPaths(['/a/um.pdf'])
    const first = q.convertAll()
    await q.convertAll()
    answer({ outputDir: '/s', outputStem: 'x', conflict: 'overwrite' })
    await first
    expect(askDestination).toHaveBeenCalledOnce()
    expect(convert).toHaveBeenCalledOnce()
  })

  it('keeps the options chosen when the conversion was requested', async () => {
    const q = useQueueStore()
    const settings = useSettingsStore()
    await q.addPaths(['/a/um.pdf', '/a/dois.pdf'])
    convert.mockImplementation(async () => {
      settings.setTarget('pdf')
      return { outputs: [], skipped: false }
    })
    await q.convertAll()
    const targets = convert.mock.calls.map((c) => (c[1] as { options: { target: string } }).options.target)
    expect(targets).toEqual(['xtch', 'xtch'])
  })

  it('asks again on retry and runs an item retried during another conversion', async () => {
    const q = useQueueStore()
    await q.addPaths(['/a/um.pdf', '/a/dois.pdf'])
    convert.mockRejectedValueOnce({ code: 'io', message: 'x' })
    let finish: (v: unknown) => void = () => {}
    convert.mockReturnValueOnce(new Promise((r) => (finish = r)))
    convert.mockResolvedValue({ outputs: [], skipped: false })
    const all = q.convertAll()
    await vi.waitFor(() => expect(q.items[1]!.status).toBe('converting'))
    await q.retry(q.items[0]!.id)
    expect(q.items[0]!.status).toBe('queued')
    finish({ outputs: [], skipped: false })
    await all
    expect(q.items.map((i) => i.status)).toEqual(['done', 'done'])
    expect(askDestination).toHaveBeenCalledTimes(2)
  })

  it('cancels everything that is still waiting', async () => {
    const q = useQueueStore()
    await q.addPaths(['/a/um.pdf', '/a/dois.pdf'])
    convert.mockImplementationOnce(async () => {
      await q.cancelAll()
      throw { code: 'cancelled', message: 'x' }
    })
    await q.convertAll()
    expect(cancelJob).toHaveBeenCalled()
    expect(convert).toHaveBeenCalledOnce()
    expect(q.items.map((i) => i.status)).toEqual(['cancelled', 'cancelled'])
  })
})

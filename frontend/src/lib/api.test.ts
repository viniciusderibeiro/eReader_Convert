import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { api, type ConvertRequest } from './api'

const fetchMock = vi.fn<(url: string, init?: RequestInit) => Promise<Response>>()

/** Resposta em pedaços que não coincidem com as linhas, como na rede. */
function stream(...chunks: string[]) {
  const encoder = new TextEncoder()
  return new Response(
    new ReadableStream({
      start(c) {
        chunks.forEach((x) => c.enqueue(encoder.encode(x)))
        c.close()
      },
    }),
  )
}

describe('api', () => {
  beforeEach(() => {
    fetchMock.mockReset()
    vi.stubGlobal('fetch', fetchMock)
  })
  afterEach(() => vi.unstubAllGlobals())

  it('sends JSON and returns the parsed answer', async () => {
    fetchMock.mockResolvedValue(Response.json({ format: 'pdf' }))
    expect(await api.inspectFile('f1')).toEqual({ format: 'pdf' })
    expect(fetchMock).toHaveBeenCalledWith('/api/files/f1/inspect', expect.objectContaining({ method: 'POST', body: '{"password":null}' }))
  })

  it('keeps the server error and recognizes a stopped server', async () => {
    fetchMock.mockResolvedValueOnce(Response.json({ code: 'corrupt', message: 'xref' }, { status: 422 }))
    await expect(api.inspectFile('f1')).rejects.toEqual({ code: 'corrupt', message: 'xref' })
    fetchMock.mockResolvedValueOnce(new Response('<html>Bad Gateway</html>', { status: 502 }))
    await expect(api.getSettings()).rejects.toMatchObject({ code: 'offline' })
    fetchMock.mockRejectedValueOnce(new TypeError('Failed to fetch'))
    await expect(api.getSettings()).rejects.toMatchObject({ code: 'offline' })
  })

  it('reads progress and result from a stream split anywhere', async () => {
    fetchMock.mockResolvedValue(
      stream('{"event":"progress","data":{"stage":"rend', 'ering","done":1,"total":2}}\n{"event":"done",', '"data":{"pages":2}}\n'),
    )
    const onProgress = vi.fn()
    const report = await api.convert('j1', { inputs: ['f1'] } as ConvertRequest, onProgress)
    expect(report).toEqual({ pages: 2 })
    expect(onProgress).toHaveBeenCalledWith({ stage: 'rendering', done: 1, total: 2 })
    expect(JSON.parse(fetchMock.mock.calls[0]![1]!.body as string)).toEqual({ jobId: 'j1', inputs: ['f1'] })
  })

  it('fails when the conversion reports an error or the stream ends early', async () => {
    fetchMock.mockResolvedValueOnce(stream('{"event":"error","data":{"code":"cancelled","message":""}}\n'))
    await expect(api.convert('j', {} as ConvertRequest, vi.fn())).rejects.toMatchObject({ code: 'cancelled' })
    fetchMock.mockResolvedValueOnce(stream('{"event":"progress","data":{}}\n'))
    await expect(api.convert('j', {} as ConvertRequest, vi.fn())).rejects.toMatchObject({ code: 'offline' })
  })

  it('ignores cancelling a conversion that already ended', async () => {
    fetchMock.mockResolvedValue(new Response(null, { status: 404 }))
    await expect(api.cancelJob('j1')).resolves.toBeUndefined()
  })

  it('escapes names in download addresses and detects deleted files', async () => {
    expect(api.outputUrl('j1', 'a/b #1.pdf')).toBe('/api/outputs/j1/a%2Fb%20%231.pdf')
    fetchMock.mockResolvedValue(new Response(null, { status: 404 }))
    await expect(api.checkDownload('/x')).rejects.toMatchObject({ code: 'expired' })
  })
})

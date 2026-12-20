import { beforeEach, describe, expect, it, vi } from 'vitest'

const invoke = vi.fn()
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...a: unknown[]) => invoke(...a),
  Channel: class {
    onmessage: (e: unknown) => void = () => {}
  },
}))

import { api, type ConvertRequest } from './api'

describe('api', () => {
  beforeEach(() => {
    invoke.mockReset()
    invoke.mockResolvedValue(undefined)
  })

  it('sends null when there is no password', async () => {
    await api.inspectFile('/a.pdf')
    expect(invoke).toHaveBeenCalledWith('inspect_file', { path: '/a.pdf', password: null })
  })

  it('forwards progress events from the channel', async () => {
    const onEvent = vi.fn()
    const request = { inputs: ['/a.pdf'] } as ConvertRequest
    await api.convert('j1', request, null, onEvent)
    const [command, payload] = invoke.mock.calls[0] as [string, { args: unknown; onEvent: { onmessage: (e: unknown) => void } }]
    expect(command).toBe('convert')
    expect(payload.args).toEqual({ jobId: 'j1', request, preset: null })
    payload.onEvent.onmessage({ event: 'progress' })
    expect(onEvent).toHaveBeenCalledWith({ event: 'progress' })
  })

  it('opens and reveals outputs by path', async () => {
    await api.openOutput('/s/a.pdf')
    await api.revealOutput('/s/a.pdf')
    expect(invoke.mock.calls).toEqual([
      ['open_output', { path: '/s/a.pdf' }],
      ['reveal_output', { path: '/s/a.pdf' }],
    ])
  })
})

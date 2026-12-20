import { describe, expect, it } from 'vitest'
import { toCommandError } from './types'

describe('toCommandError', () => {
  it('keeps backend errors and wraps anything else as internal', () => {
    const e = { code: 'io', message: 'x' }
    expect(toCommandError(e)).toBe(e)
    expect(toCommandError(new Error('falhou'))).toEqual({ code: 'internal', message: 'falhou' })
    expect(toCommandError('texto')).toEqual({ code: 'internal', message: 'texto' })
  })
})

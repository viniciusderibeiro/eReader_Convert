import { describe, expect, it } from 'vitest'
import { errorMessage } from './index'

describe('errorMessage', () => {
  it('translates known codes and falls back to the internal error', () => {
    expect(errorMessage('wrong_password')).toBe('Senha incorreta.')
    expect(errorMessage('codigo_novo')).toBe('Erro interno.')
  })
})

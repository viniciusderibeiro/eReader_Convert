import { describe, expect, it } from 'vitest'
import StateMessage from './StateMessage.vue'
import { mountApp } from '../test/helpers'

describe('StateMessage', () => {
  it('announces errors as alerts and loading as busy', () => {
    expect(mountApp(StateMessage, { title: 'x', kind: 'error' }).attributes('role')).toBe('alert')
    const loading = mountApp(StateMessage, { title: 'x', kind: 'loading', hint: 'aguarde' })
    expect(loading.attributes()).toMatchObject({ role: 'status', 'aria-busy': 'true' })
    expect(loading.text()).toContain('aguarde')
  })
})

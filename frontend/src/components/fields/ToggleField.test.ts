import { describe, expect, it } from 'vitest'
import ToggleField from './ToggleField.vue'
import { mountApp } from '../../test/helpers'

describe('ToggleField', () => {
  it('is a switch that toggles the value', async () => {
    const w = mountApp(ToggleField, { label: 'Justificar', modelValue: true })
    const toggle = w.get('[role=switch]')
    expect(toggle.attributes('aria-checked')).toBe('true')
    await toggle.trigger('click')
    expect(w.emitted('update:modelValue')?.[0]).toEqual([false])
  })
})

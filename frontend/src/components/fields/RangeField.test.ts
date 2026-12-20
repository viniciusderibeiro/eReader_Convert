import { describe, expect, it } from 'vitest'
import RangeField from './RangeField.vue'
import { mountApp } from '../../test/helpers'

describe('RangeField', () => {
  it('shows the value in pt-BR and emits numbers', async () => {
    const w = mountApp(RangeField, { label: 'Entrelinha', min: 1, max: 2, step: 0.05, digits: 2, modelValue: 1.3 })
    expect(w.text()).toContain('1,30')
    await w.get('input').setValue('1.5')
    expect(w.emitted('update:modelValue')?.[0]).toEqual([1.5])
  })
})

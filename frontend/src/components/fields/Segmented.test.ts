import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import Segmented from './Segmented.vue'

describe('Segmented', () => {
  it('is a keyboard-navigable radio group', async () => {
    const wrapper = mount(Segmented, {
      props: {
        label: 'Formato',
        modelValue: 'xtc',
        'onUpdate:modelValue': (v: string) => wrapper.setProps({ modelValue: v }),
        options: [
          { value: 'xtc', label: 'XTC' },
          { value: 'xtch', label: 'XTCH' },
        ],
      },
    })
    const radios = wrapper.findAll('[role=radio]')
    expect(radios[0]!.attributes('aria-checked')).toBe('true')
    await wrapper.find('[role=radiogroup]').trigger('keydown', { key: 'ArrowRight' })
    expect(wrapper.props('modelValue')).toBe('xtch')
  })
})

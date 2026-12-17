import { describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { nextTick } from 'vue'
import CommandPalette from './CommandPalette.vue'
import { i18n } from '../i18n'

describe('CommandPalette', () => {
  function setup() {
    const run = vi.fn()
    const wrapper = mount(CommandPalette, {
      props: {
        open: true,
        commands: [
          { id: 'a', label: 'Adicionar arquivos', run },
          { id: 'b', label: 'Tema: escuro', run: vi.fn() },
          { id: 'c', label: 'Converter tudo', disabled: true, run: vi.fn() },
        ],
      },
      global: { plugins: [i18n] },
      attachTo: document.body,
    })
    return { wrapper, run }
  }

  it('filters ignoring accents and hides disabled commands', async () => {
    const { wrapper } = setup()
    expect(wrapper.findAll('[role=option]')).toHaveLength(2)
    await wrapper.find('input').setValue('tema escur')
    expect(wrapper.findAll('[role=option]').map((o) => o.text())).toEqual(['Tema: escuro'])
    wrapper.unmount()
  })

  it('runs the active command with Enter and closes', async () => {
    const { wrapper, run } = setup()
    await nextTick()
    await wrapper.find('[role=dialog]').trigger('keydown', { key: 'Enter' })
    expect(run).toHaveBeenCalled()
    expect(wrapper.emitted('update:open')?.[0]).toEqual([false])
    wrapper.unmount()
  })
})

import { flushPromises, mount } from '@vue/test-utils'
import { defineComponent, ref } from 'vue'
import { describe, expect, it, vi } from 'vitest'
import { useForm } from './form'

interface State {
  name: string
}
interface Row {
  id: number
  name: string
}

function setup(initial: Row | null) {
  const editing = ref<Row | null>(initial)
  const save = vi.fn(async (form: State, _editing: Row | null) => ({ id: 1, name: form.name }))
  const Harness = defineComponent({
    emits: ['saved'],
    setup(_props, { emit }) {
      const { form, submit } = useForm<State, Row>(
        () => editing.value,
        (saved) => emit('saved', saved),
        {
          empty: () => ({ name: '' }),
          fromEntity: (entity) => ({ name: entity.name }),
          save,
        },
      )
      return { form, submit }
    },
    template: '<div></div>',
  })
  const wrapper = mount(Harness)
  return { wrapper, editing, save }
}

describe('useForm', () => {
  it('syncs the draft from the editing entity', () => {
    const { wrapper } = setup({ id: 1, name: 'A' })
    expect(wrapper.vm.form.name).toBe('A')
  })

  it('resets the draft when editing becomes null', async () => {
    const { wrapper, editing } = setup({ id: 1, name: 'A' })
    expect(wrapper.vm.form.name).toBe('A')
    editing.value = null
    await wrapper.vm.$nextTick()
    expect(wrapper.vm.form.name).toBe('')
  })

  it('submits, emits, and resets on create', async () => {
    const { wrapper, save } = setup(null)
    wrapper.vm.form.name = 'typed'
    wrapper.vm.submit()
    await flushPromises()
    expect(save).toHaveBeenCalledOnce()
    expect(wrapper.vm.form.name).toBe('')
    expect(wrapper.emitted('saved')).toEqual([[{ id: 1, name: 'typed' }]])
  })

  it('submits and emits without resetting on update', async () => {
    const { wrapper, save } = setup({ id: 1, name: 'A' })
    wrapper.vm.submit()
    await flushPromises()
    expect(save).toHaveBeenCalledOnce()
    expect(wrapper.vm.form.name).toBe('A')
    expect(wrapper.emitted('saved')).toEqual([[{ id: 1, name: 'A' }]])
  })
})

import { describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'
import { useEditableForm } from './page'

interface Row {
  id: number
  code: string
}

function setup() {
  const message = ref('')
  const reload = vi.fn(async () => {})
  const savedMessage = vi.fn((entity: Row, wasEditing: boolean) =>
    wasEditing ? `已更新 ${entity.code}` : `已新增 ${entity.code}`,
  )
  const host = useEditableForm<Row>(reload, message, savedMessage)
  return { host, message, reload, savedMessage }
}

describe('useEditableForm', () => {
  it('toggles the create form open and closed', () => {
    const { host } = setup()
    expect(host.showForm.value).toBe(false)
    host.toggle()
    expect(host.showForm.value).toBe(true)
    host.toggle()
    expect(host.showForm.value).toBe(false)
  })

  it('switches to a fresh create form while editing', () => {
    const { host } = setup()
    host.edit({ id: 1, code: 'VOO' })
    expect(host.showForm.value).toBe(true)
    host.toggle()
    expect(host.showForm.value).toBe(true)
    expect(host.editing.value).toBeNull()
  })

  it('cancel clears the form', () => {
    const { host } = setup()
    host.edit({ id: 1, code: 'VOO' })
    host.cancel()
    expect(host.editing.value).toBeNull()
    expect(host.showForm.value).toBe(false)
  })

  it('edit opens the form with the entity', () => {
    const { host } = setup()
    host.edit({ id: 1, code: 'VOO' })
    expect(host.editing.value).toEqual({ id: 1, code: 'VOO' })
    expect(host.showForm.value).toBe(true)
  })

  it('saved reports create, resets, and reloads', () => {
    const { host, message, reload, savedMessage } = setup()
    host.toggle()
    host.saved({ id: 1, code: 'VOO' })
    expect(savedMessage).toHaveBeenCalledWith({ id: 1, code: 'VOO' }, false)
    expect(message.value).toBe('已新增 VOO')
    expect(host.editing.value).toBeNull()
    expect(host.showForm.value).toBe(false)
    expect(reload).toHaveBeenCalledOnce()
  })

  it('saved reports update when editing', () => {
    const { host, message, savedMessage } = setup()
    host.edit({ id: 1, code: 'VOO' })
    host.saved({ id: 1, code: 'VOO' })
    expect(savedMessage).toHaveBeenCalledWith({ id: 1, code: 'VOO' }, true)
    expect(message.value).toBe('已更新 VOO')
  })
})

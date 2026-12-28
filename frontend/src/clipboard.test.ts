import { afterEach, describe, expect, it, vi } from 'vitest'
import { copyText } from './clipboard'

const clipboardDescriptor = Object.getOwnPropertyDescriptor(navigator, 'clipboard')
const execCommandDescriptor = Object.getOwnPropertyDescriptor(document, 'execCommand')

function mockClipboard(writeText?: (text: string) => Promise<void>) {
  Object.defineProperty(navigator, 'clipboard', {
    configurable: true,
    value: writeText ? { writeText } : undefined,
  })
}

function mockExecCommand(implementation: () => boolean) {
  const execCommand = vi.fn(implementation)
  Object.defineProperty(document, 'execCommand', {
    configurable: true,
    value: execCommand,
  })
  return execCommand
}

afterEach(() => {
  vi.restoreAllMocks()
  if (clipboardDescriptor) {
    Object.defineProperty(navigator, 'clipboard', clipboardDescriptor)
  } else {
    Reflect.deleteProperty(navigator, 'clipboard')
  }
  if (execCommandDescriptor) {
    Object.defineProperty(document, 'execCommand', execCommandDescriptor)
  } else {
    Reflect.deleteProperty(document, 'execCommand')
  }
  document.body.replaceChildren()
})

describe('copyText', () => {
  it('uses the modern Clipboard API and preserves the exact text', async () => {
    const text = '資產名稱/代號：\tLAN\n購買股數：\t10\n'
    const writeText = vi.fn(async (_text: string) => {})
    const execCommand = mockExecCommand(() => true)
    mockClipboard(writeText)

    await expect(copyText(text)).resolves.toBe(true)

    expect(writeText).toHaveBeenCalledExactlyOnceWith(text)
    expect(execCommand).not.toHaveBeenCalled()
    expect(document.querySelector('textarea')).toBeNull()
  })

  it('falls back to a selectable hidden textarea when the Clipboard API is unavailable', async () => {
    const text = '  first line\nsecond\tline  '
    let fallbackTextarea: HTMLTextAreaElement | null = null
    const execCommand = mockExecCommand(() => {
      fallbackTextarea = document.querySelector('textarea')
      return true
    })
    mockClipboard()

    await expect(copyText(text)).resolves.toBe(true)

    expect(execCommand).toHaveBeenCalledExactlyOnceWith('copy')
    expect(fallbackTextarea).not.toBeNull()
    expect(fallbackTextarea!.value).toBe(text)
    expect(fallbackTextarea!.readOnly).toBe(true)
    expect(fallbackTextarea!.style.position).toBe('fixed')
    expect(fallbackTextarea!.style.opacity).toBe('0')
    expect(fallbackTextarea!.selectionStart).toBe(0)
    expect(fallbackTextarea!.selectionEnd).toBe(text.length)
    expect(document.querySelector('textarea')).toBeNull()
  })

  it('falls back when the Clipboard API rejects', async () => {
    const text = 'rejected modern copy\n保留原始文字'
    const writeText = vi.fn(async (_text: string) => {
      throw new Error('permission denied')
    })
    let copiedValue: string | undefined
    const execCommand = mockExecCommand(() => {
      copiedValue = document.querySelector('textarea')?.value
      return true
    })
    mockClipboard(writeText)

    await expect(copyText(text)).resolves.toBe(true)

    expect(writeText).toHaveBeenCalledExactlyOnceWith(text)
    expect(execCommand).toHaveBeenCalledExactlyOnceWith('copy')
    expect(copiedValue).toBe(text)
  })

  it('returns false when the Clipboard API rejects and execCommand returns false', async () => {
    const writeText = vi.fn(async (_text: string) => {
      throw new Error('permission denied')
    })
    mockClipboard(writeText)
    mockExecCommand(() => false)

    await expect(copyText('not copied')).resolves.toBe(false)
    expect(document.querySelector('textarea')).toBeNull()
  })

  it('returns false and restores focus when execCommand throws', async () => {
    const button = document.createElement('button')
    document.body.appendChild(button)
    button.focus()
    mockClipboard()
    mockExecCommand(() => {
      throw new Error('copy blocked')
    })

    await expect(copyText('not copied')).resolves.toBe(false)

    expect(document.querySelector('textarea')).toBeNull()
    expect(document.activeElement).toBe(button)
  })
})

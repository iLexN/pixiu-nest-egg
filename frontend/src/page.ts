import { ref, type Ref } from 'vue'
import { toApiError, type ApiError } from './api'
import { announce } from './a11y'

type ConfirmFn = (message: string) => Promise<boolean>

let confirmFn: ConfirmFn | null = null

/** Mounted once by ConfirmDialog.vue in App.vue. */
export function registerConfirmDialog(fn: ConfirmFn) {
  confirmFn = fn
}

/** The in-app destructive-action confirm; resolves false when declined. */
export function confirmDialog(message: string): Promise<boolean> {
  if (!confirmFn) throw new Error('ConfirmDialog is not mounted')
  return confirmFn(message)
}

/** `run` options — the mutation protocol. */
export interface RunOptions {
  /** Confirm text; a declined confirm is a no-op, not an error. */
  confirm?: string
  /** Success message set after the action completes. */
  message?: string
  /** Reload the loader after success (default true). */
  reload?: boolean
}

/** The mutation runner a page hands down to its panels. */
export type PageRun = <R>(
  action: () => Promise<R>,
  opts?: RunOptions,
) => Promise<R | undefined>

/**
 * The Page lifecycle (GLOSSARY.md) — one instance per page, one per form.
 * Owns the load–mutate–report protocol: data, success message, structured
 * error, reload-after-write, confirm-before-delete. Views keep only domain
 * wiring. `reload` swaps `data` on success and keeps it on failure; every
 * failure lands in `error` as an `ApiError` — views render `error?.message`,
 * forms render its field errors. A form instance passes no loader: it only
 * submits.
 */
export function usePage<T = undefined>(loader?: () => Promise<T>) {
  const data: Ref<T | null> = ref(null)
  const message = ref('')
  const error = ref<ApiError | null>(null)
  const busy = ref(false)

  async function reload(): Promise<void> {
    error.value = null
    if (!loader) return
    try {
      data.value = await loader()
    } catch (err) {
      error.value = toApiError(err)
      announce(error.value.message, 'assertive')
    }
  }

  async function run<R>(action: () => Promise<R>, opts: RunOptions = {}): Promise<R | undefined> {
    if (opts.confirm !== undefined && !(await confirmDialog(opts.confirm))) return undefined
    busy.value = true
    error.value = null
    message.value = ''
    try {
      const result = await action()
      if (opts.message !== undefined) {
        message.value = opts.message
        announce(opts.message, 'polite')
      }
      if (opts.reload !== false) await reload()
      return result
    } catch (err) {
      error.value = toApiError(err)
      announce(error.value.message, 'assertive')
      return undefined
    } finally {
      busy.value = false
    }
  }

  return { data, message, error, busy, reload, run }
}

/**
 * The Form host (GLOSSARY.md) — a page's editable-form state machine and the
 * save → report → reload handoff. `reload` and `message` come from the page's
 * `usePage`; `savedMessage(entity, wasEditing)` names the success message
 * before the form resets, so a create/edit split stays possible.
 */
export function useEditableForm<T>(
  reload: () => Promise<void>,
  message: Ref<string>,
  savedMessage: (entity: T, wasEditing: boolean) => string,
) {
  const editing = ref<T | null>(null)
  const showForm = ref(false)

  function toggle() {
    // While editing, the 新增 button switches to a fresh create form.
    showForm.value = editing.value ? true : !showForm.value
    editing.value = null
  }

  function cancel() {
    editing.value = null
    showForm.value = false
  }

  function edit(entity: T) {
    editing.value = entity
    showForm.value = true
  }

  function saved(entity: T) {
    const wasEditing = editing.value !== null
    message.value = savedMessage(entity, wasEditing)
    editing.value = null
    showForm.value = false
    void reload()
  }

  return { editing, showForm, toggle, cancel, edit, saved }
}

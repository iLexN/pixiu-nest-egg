import { reactive, useId, watch, type UnwrapNestedRefs } from 'vue'
import { usePage } from './page'

/** The per-form lifecycle callbacks — the only things that vary per entity. */
export interface FormOptions<S extends object, R> {
  /** The empty draft state (fresh defaults, e.g. `todayIso()`, `stocks[0]`). */
  empty: () => S
  /** Map an editing entity onto the draft state. */
  fromEntity: (editing: R) => S
  /** Build the payload, call the API (create vs update), return the saved row. */
  save: (form: UnwrapNestedRefs<S>, editing: R | null) => Promise<R>
  /** Optional post-create reset; defaults to re-running `empty`. */
  onCreate?: (form: UnwrapNestedRefs<S>) => void
}

/**
 * The Form lifecycle (GLOSSARY.md) — one form's draft state, the editing
 * sync (`empty` ↔ `fromEntity`), the submit-through-`run` protocol, and
 * reset-on-create. `editing` is a getter so a form can pass `() =>
 * props.editing`; `loader` forwards to `usePage` for forms that fetch extra
 * options (e.g. 扣自 accounts).
 */
export function useForm<S extends object, R>(
  editing: () => R | null,
  emit: (saved: R) => void,
  opts: FormOptions<S, R>,
  loader?: () => Promise<void>,
) {
  const form = reactive<S>(opts.empty())
  const { error, busy, run, reload } = usePage(loader)
  const uid = useId()

  function reset() {
    Object.assign(form, opts.empty())
  }

  watch(
    editing,
    (entity) => {
      if (entity === null) reset()
      else Object.assign(form, opts.fromEntity(entity))
    },
    { immediate: true },
  )

  function submit() {
    void run(
      async () => {
        const saved = await opts.save(form, editing())
        if (editing() === null) {
          if (opts.onCreate) opts.onCreate(form)
          else reset()
        }
        emit(saved)
      },
      { reload: false },
    )
  }

  return { form, submit, reset, busy, error, uid, reload }
}

<script setup lang="ts">
import { ref } from 'vue'
import { fmtMoney } from '../format'
import type { PageRun } from '../page'

const props = defineProps<{
  /** Stored value; seeds the draft when editing opens. */
  value: number | null
  /** Error-copy stem — messages read `${label}必須是數字` / `${label}必須是非負數字`. */
  label: string
  /** An empty draft saves `null` (clears the stored value) instead of failing. */
  nullable?: boolean
  /** Skip the non-negative check — the draft may go below zero. */
  allowNegative?: boolean
  /** Error for a non-finite entry; defaults to `${label}必須是數字`. */
  numberMessage?: string
  /** Success message handed to `run` (none by default). */
  message?: string
  /** The page's mutation runner — owns error/message/reload. */
  run: PageRun
  /** The write itself; called with the validated amount. */
  onSave: (amount: number | null) => Promise<unknown>
}>()

// Per-instance state — no shared `editing*` key, so two cells can never open
// at once because their ids happened to match.
const editing = ref(false)
const draft = ref('')

function startEdit() {
  draft.value = props.value === null ? '' : String(props.value)
  editing.value = true
}

function cancel() {
  editing.value = false
}

function save() {
  props.run(async () => {
    const text = String(draft.value).trim()
    const parsed = text === '' ? null : Number(text)
    if (parsed === null) {
      if (!props.nullable) throw new Error(`${props.label}必須是數字`)
    } else if (!Number.isFinite(parsed)) {
      throw new Error(props.numberMessage ?? `${props.label}必須是數字`)
    } else if (parsed < 0 && !props.allowNegative) {
      throw new Error(`${props.label}必須是非負數字`)
    }
    await props.onSave(parsed)
    editing.value = false
  }, { message: props.message })
}
</script>

<template>
  <template v-if="editing">
    <input
      v-model="draft"
      type="number"
      step="any"
      inputmode="decimal"
      class="cell-input"
      :aria-label="label"
      @keydown.enter="(e) => !e.isComposing && save()"
      @keydown.esc="cancel"
    />
    <button type="button" class="link" @click="save">儲存</button>
    <button type="button" class="link" @click="cancel">取消</button>
  </template>
  <slot v-else name="display" :start-edit="startEdit">
    {{ fmtMoney(value) || '—' }}
    <button type="button" class="link" @click="startEdit">編輯</button>
  </slot>
</template>

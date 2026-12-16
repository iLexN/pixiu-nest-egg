<script setup lang="ts">
import { ref } from 'vue'
import { registerConfirmDialog } from '../page'

const dialog = ref<HTMLDialogElement | null>(null)
const message = ref('')
let resolve: ((ok: boolean) => void) | null = null

function ask(text: string): Promise<boolean> {
  message.value = text
  return new Promise((ok) => {
    resolve = ok
    dialog.value?.showModal()
  })
}

function onClose() {
  const el = dialog.value
  const confirmed = el?.returnValue === 'ok'
  if (el) el.returnValue = ''
  resolve?.(confirmed)
  resolve = null
}

registerConfirmDialog(ask)
</script>

<template>
  <dialog ref="dialog" closedby="any" aria-labelledby="confirm-message" @close="onClose">
    <h1 id="confirm-message">{{ message }}</h1>
    <form method="dialog">
      <button autofocus value="cancel">取消</button>
      <button value="ok">確定</button>
    </form>
  </dialog>
</template>

<style scoped>
dialog {
  border: 1px solid var(--border-strong);
  border-radius: 6px;
  padding: 1rem 1.25rem;
  background: var(--card);
  color: inherit;
}
dialog:modal {
  overscroll-behavior: contain;
}
dialog::backdrop {
  overflow: hidden;
  overscroll-behavior: contain;
  background: rgb(27 42 56 / 40%);
}
h1 {
  margin: 0 0 1rem;
  font-size: 1rem;
}
form {
  display: flex;
  justify-content: flex-end;
  gap: 0.5rem;
}
</style>

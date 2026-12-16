<script setup lang="ts">
import { ref, useId } from 'vue'

const props = withDefaults(defineProps<{
  /** Show a 收訖 action first in the menu. */
  receive?: boolean
  /** Show a 隱藏/顯示 action; `hidden` flips the label. */
  hideable?: boolean
  hidden?: boolean
  /** Show a 複製 action before 編輯. */
  copyable?: boolean
  /** Show a 加到日曆 action before 編輯. */
  calendar?: boolean
  /** Show the 刪除 action (default true). */
  removable?: boolean
}>(), { removable: true })

const emit = defineEmits<{
  receive: []
  hide: []
  copy: []
  calendar: []
  edit: []
  remove: []
}>()

const menuId = useId()
const anchorName = `--row-actions-${menuId}`
const trigger = ref<HTMLButtonElement | null>(null)
const menu = ref<HTMLElement | null>(null)
const expanded = ref(false)
// Set on keydown so a keyboard-opened menu focuses its first item; a
// pointer-opened menu leaves focus on the trigger.
let keyboardOpen = false

function menuItems(): HTMLElement[] {
  return Array.from(menu.value?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])
}

function onTriggerKeydown(event: KeyboardEvent) {
  if (event.key !== 'Enter' && event.key !== ' ' && event.key !== 'ArrowDown') return
  keyboardOpen = true
  if (event.key === 'ArrowDown') {
    event.preventDefault()
    if (expanded.value) menuItems()[0]?.focus()
    else trigger.value?.click()
  }
}

function onToggle(event: Event) {
  const { newState } = event as ToggleEvent
  expanded.value = newState === 'open'
  if (newState === 'open') {
    if (keyboardOpen) menuItems()[0]?.focus()
  } else {
    keyboardOpen = false
  }
}

function onMenuKeydown(event: KeyboardEvent) {
  const items = menuItems()
  const index = items.indexOf(document.activeElement as HTMLElement)
  switch (event.key) {
    case 'ArrowDown':
      items[(index + 1) % items.length]?.focus()
      break
    case 'ArrowUp':
      items[(index - 1 + items.length) % items.length]?.focus()
      break
    case 'Home':
      items[0]?.focus()
      break
    case 'End':
      items[items.length - 1]?.focus()
      break
    case 'Escape':
      // Focus restoration varies across engines; do it explicitly.
      menu.value?.hidePopover()
      trigger.value?.focus()
      break
    default:
      return
  }
  event.preventDefault()
}

function pick(action: 'receive' | 'hide' | 'copy' | 'calendar' | 'edit' | 'remove') {
  menu.value?.hidePopover()
  trigger.value?.focus()
  if (action === 'receive') emit('receive')
  else if (action === 'hide') emit('hide')
  else if (action === 'copy') emit('copy')
  else if (action === 'calendar') emit('calendar')
  else if (action === 'edit') emit('edit')
  else emit('remove')
}
</script>

<template>
  <div class="row-menu">
    <button
      ref="trigger"
      type="button"
      class="link"
      aria-label="操作"
      aria-haspopup="menu"
      :aria-expanded="expanded"
      :style="{ 'anchor-name': anchorName }"
      v-bind="{ commandfor: menuId, command: 'toggle-popover' }"
      @keydown="onTriggerKeydown"
    >
      ⋯
    </button>
    <div
      ref="menu"
      :id="menuId"
      role="menu"
      class="menu"
      :style="{ 'position-anchor': anchorName }"
      v-bind="{ popover: 'auto' }"
      @toggle="onToggle"
      @keydown="onMenuKeydown"
    >
      <button v-if="props.receive" type="button" role="menuitem" class="link" @click="pick('receive')">
        收訖
      </button>
      <button v-if="props.hideable" type="button" role="menuitem" class="link" @click="pick('hide')">
        {{ props.hidden ? '顯示' : '隱藏' }}
      </button>
      <button v-if="props.copyable" type="button" role="menuitem" class="link" @click="pick('copy')">
        複製
      </button>
      <button v-if="props.calendar" type="button" role="menuitem" class="link" @click="pick('calendar')">
        加到日曆
      </button>
      <button type="button" role="menuitem" class="link" @click="pick('edit')">編輯</button>
      <button
        v-if="props.removable"
        type="button"
        role="menuitem"
        class="link danger"
        @click="pick('remove')"
      >
        刪除
      </button>
    </div>
  </div>
</template>

<style scoped>
.row-menu {
  display: inline-block;
}
.menu {
  inset: auto;
  margin: 0;
  padding: 0.15rem 0;
  border: 1px solid var(--border-strong);
  border-radius: 4px;
  background: var(--card);
  box-shadow: 0 2px 6px rgb(41 37 36 / 15%);
  position-area: block-end span-inline-start;
  position-try-fallbacks: flip-block, flip-inline, flip-block flip-inline;
}
.menu .link {
  display: block;
  width: 100%;
  min-width: 4rem;
  padding: 0.3rem 0.75rem;
  text-align: left;
}
</style>

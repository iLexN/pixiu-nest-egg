import { ref } from 'vue'
import type { ApiError } from './api'

/**
 * Shared live-region state mounted once by Announcer.vue in App.vue. Views
 * call `announce` rather than rendering anything themselves.
 */
export const announcer = {
  polite: ref(''),
  assertive: ref(''),
}

const clearTimers = new WeakMap<object, ReturnType<typeof setTimeout>>()

/** Announce `text` to assistive tech; identical repeats announce again. */
export function announce(text: string, priority: 'polite' | 'assertive' = 'polite') {
  const region = priority === 'assertive' ? announcer.assertive : announcer.polite
  region.value = ''
  requestAnimationFrame(() => {
    region.value = text
  })
  clearTimeout(clearTimers.get(region))
  clearTimers.set(
    region,
    setTimeout(() => {
      region.value = ''
    }, 5000),
  )
}

/** aria bindings for a control whose `field` may carry a server error. */
export function fieldA11y(error: ApiError | null, field: string, id: string) {
  const invalid = error?.fieldMessage(field) !== undefined
  return {
    'aria-invalid': invalid || undefined,
    'aria-describedby': invalid ? id : undefined,
  }
}

<script setup lang="ts">
defineProps<{
  /** Whether the goal is already reached; reached goals have no forecast. */
  reached: boolean
  /** Backend-computed forecast date (`YYYY-MM-DD`), null while unavailable. */
  eta: string | null
  /** Backend-computed strict-after-target flag. */
  etaAfterTarget: boolean
}>()
</script>

<template>
  <td class="num" :class="{ negative: etaAfterTarget }">
    {{ reached ? '已達成' : eta || '—' }}
    <span v-if="etaAfterTarget" class="visually-hidden">（遲於目標日期）</span>
  </td>
</template>

<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{
  /** The entered 收訖日 (YYYY-MM-DD, '' while unset). */
  receivedAt: string
  /** The deposit's contract 到期日. */
  endDate: string
}>()

/** 提早贖回: a 收訖日 before the contract 到期日 shortens it to the 收訖日. */
const earlyRedemption = computed(
  () => props.receivedAt !== '' && props.receivedAt < props.endDate,
)
</script>

<template>
  <p v-if="earlyRedemption" class="muted">提早贖回：到期日將改為收訖日</p>
</template>

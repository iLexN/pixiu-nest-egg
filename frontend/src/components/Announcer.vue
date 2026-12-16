<script setup lang="ts">
import { announcer } from '../a11y'
</script>

<template>
  <div class="visually-hidden">
    <div role="status">{{ announcer.polite.value }}</div>
    <div role="alert">{{ announcer.assertive.value }}</div>
  </div>
</template>

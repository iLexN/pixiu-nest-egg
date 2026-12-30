<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { api } from '../api'
import TrendChart from '../components/TrendChart.vue'
import { usePage } from '../page'

const { data, error, reload } = usePage(() => api.listMonths())
const recentMonths = computed(() => (data.value ?? []).slice(-7))

onMounted(reload)
</script>

<template>
  <p v-if="error" class="error">{{ error.message }}</p>

  <div v-if="data" class="card trend-card">
    <h3>資產趨勢</h3>
    <TrendChart :months="recentMonths" />
  </div>
</template>

<style scoped>
.trend-card {
  width: 100%;
}
h3 {
  margin: 0 0 0.75rem;
  font-size: 1rem;
}
</style>

<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { api, type Assessment } from '../api'
import { usePage } from '../page'

const { data, error, reload } = usePage(() => api.assessment())

/** The fired cards in the response's display order. */
const assessments = computed(() => data.value?.assessments ?? [])

/**
 * The CSS class carrying a level's colour, switched on the envelope's own
 * Chinese label. The labels are wire values, so they stay string literals;
 * the switch is exhaustive, so a new severity fails the type check.
 */
function severityClass(severity: Assessment['severity']): string {
  switch (severity) {
    case '需行動':
      return 'needs-action'
    case '留意':
      return 'watch'
    case '正面':
      return 'positive'
  }
}

onMounted(reload)
</script>

<template>
  <p v-if="error" class="error">{{ error?.message }}</p>

  <template v-if="data">
    <div v-if="assessments.length === 0" class="card all-clear">
      <h3>評估</h3>
      <p class="muted">一切如常 — 無需行動</p>
    </div>

    <div v-else class="card">
      <h3>評估</h3>
      <div
        v-for="(assessment, index) in assessments"
        :key="`${assessment.rule_key}-${assessment.refs[0]?.label ?? index}`"
        class="assessment-card"
        :class="severityClass(assessment.severity)"
      >
        <div class="assessment-head">
          <span class="assessment-tag">{{ assessment.domain }}</span>
          <span class="assessment-severity" :class="severityClass(assessment.severity)">
            {{ assessment.severity }}
          </span>
        </div>
        <p class="assessment-text">{{ assessment.text }}</p>
      </div>
    </div>
  </template>
</template>

<style scoped>
h3 {
  margin: 0 0 0.5rem;
  font-size: 1rem;
}

.all-clear p {
  margin: 0;
}

.assessment-card {
  background: var(--surface-alt);
  border: 1px solid var(--border);
  border-radius: 4px;
  padding: 0.5rem 0.75rem;
}

.assessment-card + .assessment-card {
  margin-top: 0.5rem;
}

/* Severity styling: the left edge carries the level's colour. */
.assessment-card.needs-action {
  border-left: 4px solid var(--negative);
}

.assessment-card.watch {
  border-left: 4px solid var(--highlight);
}

.assessment-card.positive {
  border-left: 4px solid var(--positive);
}

.assessment-head {
  display: flex;
  gap: 0.5rem;
  align-items: baseline;
}

.assessment-tag {
  font-size: 0.8rem;
  color: var(--muted);
}

.assessment-severity {
  font-size: 0.8rem;
}

.assessment-severity.needs-action {
  color: var(--negative);
}

.assessment-severity.positive {
  color: var(--positive);
}

.assessment-text {
  margin: 0.25rem 0 0;
}
</style>

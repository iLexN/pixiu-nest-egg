<script setup lang="ts">
import { computed, ref } from 'vue'
import type { MonthStat } from '../api'
import { fmtMoney } from '../format'

const props = defineProps<{ months: MonthStat[] }>()

const WIDTH = 960
const HEIGHT = 360
const LEFT = 112
const RIGHT = 24
const TOP = 24
const BOTTOM = 48
const PLOT_WIDTH = WIDTH - LEFT - RIGHT
const PLOT_HEIGHT = HEIGHT - TOP - BOTTOM
const TICK_COUNT = 5

const SERIES = [
  { key: 'total_assets', label: '總數', className: 'total' },
  { key: 'liquid_assets', label: '流動資產', className: 'liquid' },
] as const

type SeriesKey = (typeof SERIES)[number]['key']
interface ChartPoint {
  index: number
  x: number
  y: number
  value: number
}

const activeIndex = ref<number | null>(null)
const values = computed(() =>
  props.months
    .flatMap((month) => [month.total_assets, month.liquid_assets])
    .filter((value): value is number => value !== null),
)
const hasValues = computed(() => values.value.length > 0)

const domain = computed(() => {
  const min = Math.min(...values.value)
  const max = Math.max(...values.value)
  const padding = min === max ? Math.max(Math.abs(min) * 0.05, 1) : (max - min) * 0.1
  return { min: min - padding, max: max + padding }
})

const ticks = computed(() => {
  const { min, max } = domain.value
  return Array.from(
    { length: TICK_COUNT },
    (_, index) => min + ((max - min) * index) / (TICK_COUNT - 1),
  )
})

function xAt(index: number): number {
  if (props.months.length <= 1) return LEFT + PLOT_WIDTH / 2
  return LEFT + (index / (props.months.length - 1)) * PLOT_WIDTH
}

function yAt(value: number): number {
  const { min, max } = domain.value
  return TOP + ((max - value) / (max - min)) * PLOT_HEIGHT
}

const chartSeries = computed(() =>
  SERIES.map((series) => {
    const segments: ChartPoint[][] = []
    let segment: ChartPoint[] = []

    props.months.forEach((month, index) => {
      const value = month[series.key as SeriesKey]
      if (value === null) {
        if (segment.length > 0) segments.push(segment)
        segment = []
        return
      }
      segment.push({ index, x: xAt(index), y: yAt(value), value })
    })
    if (segment.length > 0) segments.push(segment)

    return {
      ...series,
      paths: segments.map((points) =>
        points.map((point, index) => `${index === 0 ? 'M' : 'L'} ${point.x} ${point.y}`).join(' '),
      ),
      points: segments.flat(),
    }
  }),
)

const hoverRegions = computed(() =>
  props.months.map((month, index) => {
    const x = xAt(index)
    const start = index === 0 ? LEFT : (xAt(index - 1) + x) / 2
    const end = index === props.months.length - 1 ? LEFT + PLOT_WIDTH : (x + xAt(index + 1)) / 2
    return { month, index, x: start, width: end - start }
  }),
)

const activeMonth = computed(() =>
  activeIndex.value === null ? null : (props.months[activeIndex.value] ?? null),
)
const tooltipLeft = computed(() =>
  activeIndex.value === null ? '0' : `${(xAt(activeIndex.value) / WIDTH) * 100}%`,
)

function hoverLabel(month: MonthStat): string {
  return `${month.month}，總數 ${fmtMoney(month.total_assets) || '—'}，流動資產 ${fmtMoney(month.liquid_assets) || '—'}`
}
</script>

<template>
  <div class="trend-chart">
    <div v-if="hasValues" class="legend" aria-label="圖例">
      <span v-for="series in SERIES" :key="series.key">
        <span class="legend-line" :class="series.className" aria-hidden="true"></span>
        {{ series.label }}
      </span>
    </div>

    <p v-if="!hasValues" class="muted no-data">暫無資產趨勢資料</p>
    <div v-else class="chart-shell">
      <svg
        :viewBox="`0 0 ${WIDTH} ${HEIGHT}`"
        role="img"
        aria-label="最近七個月總數及流動資產趨勢"
        @mouseleave="activeIndex = null"
      >
        <g class="grid" aria-hidden="true">
          <line
            v-for="tick in ticks"
            :key="tick"
            :x1="LEFT"
            :x2="LEFT + PLOT_WIDTH"
            :y1="yAt(tick)"
            :y2="yAt(tick)"
          />
        </g>
        <g class="axis" aria-hidden="true">
          <line :x1="LEFT" :x2="LEFT" :y1="TOP" :y2="TOP + PLOT_HEIGHT" />
          <line
            :x1="LEFT"
            :x2="LEFT + PLOT_WIDTH"
            :y1="TOP + PLOT_HEIGHT"
            :y2="TOP + PLOT_HEIGHT"
          />
        </g>
        <g class="tick-labels" aria-hidden="true">
          <text
            v-for="tick in ticks"
            :key="tick"
            :x="LEFT - 10"
            :y="yAt(tick) + 4"
            text-anchor="end"
          >
            {{ fmtMoney(tick) }}
          </text>
        </g>
        <g class="month-labels" aria-hidden="true">
          <text
            v-for="(month, index) in months"
            :key="month.month"
            :x="xAt(index)"
            :y="HEIGHT - 16"
            text-anchor="middle"
          >
            {{ month.month }}
          </text>
        </g>

        <line
          v-if="activeMonth && activeIndex !== null"
          class="active-line"
          :x1="xAt(activeIndex)"
          :x2="xAt(activeIndex)"
          :y1="TOP"
          :y2="TOP + PLOT_HEIGHT"
          aria-hidden="true"
        />

        <g v-for="series in chartSeries" :key="series.key" aria-hidden="true">
          <path
            v-for="(path, index) in series.paths"
            :key="index"
            class="series-line"
            :class="series.className"
            :d="path"
          />
          <circle
            v-for="point in series.points"
            :key="point.index"
            class="series-point"
            :class="[series.className, { active: activeIndex === point.index }]"
            :cx="point.x"
            :cy="point.y"
            :r="activeIndex === point.index ? 5 : 3.5"
          />
        </g>

        <rect
          v-for="region in hoverRegions"
          :key="region.month.month"
          class="hover-target"
          :x="region.x"
          :y="TOP"
          :width="region.width"
          :height="PLOT_HEIGHT"
          tabindex="0"
          :aria-label="hoverLabel(region.month)"
          @mouseenter="activeIndex = region.index"
          @focus="activeIndex = region.index"
          @blur="activeIndex = null"
        />
      </svg>

      <div
        v-if="activeMonth"
        class="tooltip"
        :style="{ left: `clamp(0rem, calc(${tooltipLeft} - 6rem), calc(100% - 12rem))` }"
        role="status"
      >
        <strong>{{ activeMonth.month }}</strong>
        <span><i class="tooltip-swatch total"></i>總數：{{ fmtMoney(activeMonth.total_assets) || '—' }}</span>
        <span><i class="tooltip-swatch liquid"></i>流動資產：{{ fmtMoney(activeMonth.liquid_assets) || '—' }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.legend {
  display: flex;
  flex-wrap: wrap;
  gap: 1rem;
  margin-bottom: 0.5rem;
  font-size: 0.85rem;
}
.legend > span {
  display: inline-flex;
  align-items: center;
  gap: 0.4rem;
}
.legend-line {
  display: inline-block;
  width: 1.5rem;
  border-top: 3px solid;
}
.total {
  color: var(--accent);
}
.liquid {
  color: var(--positive);
}
.chart-shell {
  position: relative;
}
svg {
  display: block;
  width: 100%;
  height: auto;
  overflow: visible;
}
.grid line {
  stroke: var(--border);
  stroke-width: 1;
}
.axis line {
  stroke: var(--border-strong);
  stroke-width: 1;
}
.tick-labels,
.month-labels {
  fill: var(--muted);
  font-size: 12px;
}
.series-line {
  fill: none;
  stroke: currentColor;
  stroke-width: 3;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.series-point {
  fill: var(--card);
  stroke: currentColor;
  stroke-width: 2.5;
}
.series-point.active {
  fill: currentColor;
}
.active-line {
  stroke: var(--border-strong);
  stroke-width: 1;
  stroke-dasharray: 4 4;
}
.hover-target {
  fill: transparent;
  cursor: crosshair;
  outline: none;
}
.tooltip {
  position: absolute;
  top: 0.5rem;
  z-index: 1;
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  width: 12rem;
  max-width: 100%;
  padding: 0.6rem 0.75rem;
  border: 1px solid var(--border-strong);
  border-radius: 4px;
  background: var(--card);
  box-shadow: 0 2px 8px rgb(27 42 56 / 15%);
  font-size: 0.85rem;
  pointer-events: none;
}
.tooltip > span {
  font-variant-numeric: tabular-nums;
}
.tooltip-swatch {
  display: inline-block;
  width: 0.6rem;
  height: 0.6rem;
  margin-right: 0.35rem;
  border-radius: 50%;
  background: currentColor;
}
.no-data {
  margin: 2rem 0;
  text-align: center;
}
</style>

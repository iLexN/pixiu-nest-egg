<script setup lang="ts">
import { computed } from 'vue'
import type { Dividend, Market } from '../api'
import { fmtMoney, fmtPercent, fmtPrice, fmtShares } from '../format'
import RowActions from './RowActions.vue'

const props = defineProps<{
  dividends: Dividend[]
  market: Market
  /** Show a 收訖 action and the 預期派息 column on pending rows. */
  receivable?: boolean
  emptyText?: string
}>()

const emit = defineEmits<{
  receive: [Dividend]
  edit: [Dividend]
  remove: [Dividend]
}>()

const columns = computed(() => (props.receivable ? 9 : props.market === 'US' ? 12 : 11))
</script>

<template>
  <table>
    <caption class="visually-hidden">派息</caption>
    <thead>
      <tr>
        <th scope="col">派息日</th>
        <th scope="col">股票</th>
        <th scope="col" class="num">股數</th>
        <th scope="col" class="num">總買入成本</th>
        <th scope="col" class="num">每股</th>
        <th scope="col" v-if="props.receivable" class="num">預期派息</th>
        <th scope="col" class="num">息率</th>
        <template v-if="!props.receivable">
          <th scope="col" class="num">實收派息</th>
          <th scope="col" v-if="props.market === 'US'" class="num">Tax</th>
          <th scope="col" class="num">現價</th>
          <th scope="col" class="num">息率</th>
        </template>
        <th scope="col">備註</th>
        <th scope="col"></th>
      </tr>
    </thead>
    <tbody>
      <tr v-for="dividend in props.dividends" :key="dividend.id">
        <td>{{ dividend.pay_date }}</td>
        <td>{{ dividend.code }}</td>
        <td class="num">{{ fmtShares(dividend.shares_held) }}</td>
        <td class="num">{{ fmtMoney(dividend.buy_cost) }}</td>
        <td class="num">{{ fmtPrice(dividend.per_share) }}</td>
        <td v-if="props.receivable" class="num">{{ fmtMoney(dividend.estimated_amount) }}</td>
        <td class="num">{{ fmtPercent(dividend.yield_on_cost) }}</td>
        <template v-if="!props.receivable">
          <td class="num">{{ fmtMoney(dividend.received_amount) }}</td>
          <td v-if="props.market === 'US'" class="num">{{ fmtMoney(dividend.withholding_tax) }}</td>
          <td class="num">{{ fmtPrice(dividend.received_price) }}</td>
          <td class="num">{{ fmtPercent(dividend.yield_on_price) }}</td>
        </template>
        <td class="note">{{ dividend.note ?? '' }}</td>
        <td class="row-actions">
          <RowActions
            :receive="props.receivable && dividend.status === 'PENDING'"
            @receive="emit('receive', dividend)"
            @edit="emit('edit', dividend)"
            @remove="emit('remove', dividend)"
          />
        </td>
      </tr>
      <tr v-if="props.dividends.length === 0">
        <td :colspan="columns" class="muted">{{ props.emptyText ?? '沒有派息記錄' }}</td>
      </tr>
    </tbody>
  </table>
</template>

<style scoped>
.note {
  max-width: 16rem;
  font-size: 0.8rem;
  white-space: pre-line;
}
.row-actions {
  white-space: nowrap;
}
</style>

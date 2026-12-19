<script setup lang="ts">
import type { Stock } from '../api'
import { fmtPrice } from '../format'
import RowActions from './RowActions.vue'

const props = defineProps<{
  stocks: Stock[]
}>()

const emit = defineEmits<{
  hide: [Stock]
  edit: [Stock]
  remove: [Stock]
}>()
</script>

<template>
  <table>
    <caption class="visually-hidden">股票列表</caption>
    <thead>
      <tr>
        <th scope="col">股票代碼</th>
        <th scope="col">股票</th>
        <th scope="col">交易所</th>
        <th scope="col">類別</th>
        <th scope="col" class="num">現價</th>
        <th scope="col" class="num">PE</th>
        <th scope="col" class="num">EPS</th>
        <th scope="col" class="num">52週高</th>
        <th scope="col" class="num">52週低</th>
        <th scope="col">備註</th>
        <th scope="col"></th>
      </tr>
    </thead>
    <tbody>
      <tr v-for="stock in props.stocks" :key="stock.id" :class="{ inactive: !stock.is_active }">
        <td>{{ stock.code }}</td>
        <td>{{ stock.ticker ?? '' }}</td>
        <td>{{ stock.exchange ?? '' }}</td>
        <td>{{ stock.sector ?? '' }}</td>
        <td class="num">{{ fmtPrice(stock.manual_price) }}</td>
        <td class="num">{{ fmtPrice(stock.pe) }}</td>
        <td class="num">{{ fmtPrice(stock.eps) }}</td>
        <td class="num">{{ fmtPrice(stock.high52) }}</td>
        <td class="num">{{ fmtPrice(stock.low52) }}</td>
        <td class="note">{{ stock.note ?? '' }}</td>
        <td class="row-actions">
          <RowActions
            hideable
            :hidden="!stock.is_active"
            @hide="emit('hide', stock)"
            @edit="emit('edit', stock)"
            @remove="emit('remove', stock)"
          />
        </td>
      </tr>
      <tr v-if="props.stocks.length === 0">
        <td colspan="11" class="muted">尚未有股票</td>
      </tr>
    </tbody>
  </table>
</template>

<style scoped>
.note {
  max-width: 16rem;
  font-size: 0.8rem;
  white-space: pre-wrap;
}
.row-actions {
  white-space: nowrap;
}
.inactive {
  opacity: 0.45;
}
</style>

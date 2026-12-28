<script setup lang="ts">
import { computed, ref } from 'vue'
import type { Stock, Trade } from '../api'
import { copyText } from '../clipboard'
import { fmtMoney, fmtPercent, fmtPrice, fmtShares, signClass } from '../format'
import RowActions from './RowActions.vue'

const props = defineProps<{
  trades: Trade[]
  stocks: Stock[]
  order: 'asc' | 'desc'
}>()

const emit = defineEmits<{
  edit: [Trade]
  remove: [Trade]
  'toggle-order': []
}>()

const totalCost = computed(() =>
  props.trades
    .filter((trade) => trade.trade_type === 'BUY')
    .reduce((sum, trade) => sum + trade.total, 0),
)

const priceByStock = computed(
  () => new Map(props.stocks.map((stock) => [stock.id, stock.manual_price])),
)

function currentPrice(trade: Trade): number | null {
  return priceByStock.value.get(trade.stock_id) ?? null
}

function priceClassFor(trade: Trade): string {
  const current = currentPrice(trade)
  if (trade.trade_type !== 'BUY' || trade.unit_price_incl_fee === null || current === null) {
    return ''
  }
  return signClass(current - trade.unit_price_incl_fee)
}

function returnPercent(trade: Trade): number | null {
  const current = currentPrice(trade)
  const avg = trade.unit_price_incl_fee
  if (current === null || avg === null || avg === 0) return null
  return (current - avg) / avg
}

function returnClassFor(trade: Trade): string {
  return trade.trade_type === 'BUY' ? signClass(returnPercent(trade)) : ''
}

const copiedId = ref<number | null>(null)
const copyErrorId = ref<number | null>(null)

/** Raw stored values, one label：\tvalue per line — paste-ready for other forms. */
async function copyTrade(trade: Trade) {
  const buy = trade.trade_type === 'BUY'
  const text = [
    `資產名稱/代號：\t${trade.code}`,
    `${buy ? '購買股數' : '賣出股數'}：\t${String(trade.shares)}`,
    `${buy ? '買入價格' : '賣出價格'}：\t$${String(trade.unit_price)}`,
    `${buy ? '買入日期' : '賣出日期'}：\t${trade.trade_date}`,
  ].join('\n')
  const copied = await copyText(text).catch(() => false)
  if (copied) {
    copiedId.value = trade.id
    copyErrorId.value = null
    setTimeout(() => {
      if (copiedId.value === trade.id) copiedId.value = null
    }, 1500)
  } else {
    copiedId.value = null
    copyErrorId.value = trade.id
  }
}
</script>

<template>
  <table>
    <caption class="visually-hidden">交易記錄</caption>
    <thead>
      <tr>
        <th scope="col" class="sortable" @click="emit('toggle-order')">
          日期 <span aria-hidden="true">{{ props.order === 'asc' ? '▲' : '▼' }}</span>
        </th>
        <th scope="col">股票代碼</th>
        <th scope="col">類別</th>
        <th scope="col" class="num">股數</th>
        <th scope="col" class="num">單價</th>
        <th scope="col" class="num">手續費</th>
        <th scope="col" class="num">買入總額</th>
        <th scope="col" class="num" title="買入總額 ÷ 股數">平均單價</th>
        <th scope="col" class="num">現價</th>
        <th scope="col" class="num" title="(現價 − 平均單價（含手續費）) ÷ 平均單價（含手續費）">報酬率</th>
        <th scope="col">備註</th>
        <th scope="col"></th>
      </tr>
    </thead>
    <tbody>
      <tr v-for="trade in props.trades" :key="trade.id">
        <td>{{ trade.trade_date }}</td>
        <td>{{ trade.code }}</td>
        <td>{{ trade.trade_type === 'BUY' ? '買入' : '賣出' }}</td>
        <td class="num">{{ fmtShares(trade.shares) }}</td>
        <td class="num">{{ fmtPrice(trade.unit_price) }}</td>
        <td class="num">{{ fmtMoney(trade.fee) }}</td>
        <td class="num">{{ fmtMoney(trade.total) }}</td>
        <td class="num">{{ fmtPrice(trade.unit_price_incl_fee) }}</td>
        <td class="num" :class="priceClassFor(trade)">{{ fmtPrice(currentPrice(trade)) }}</td>
        <td class="num" :class="returnClassFor(trade)">{{ fmtPercent(returnPercent(trade)) }}</td>
        <td class="note">{{ trade.note ?? '' }}</td>
        <td class="row-actions">
          <span v-if="copiedId === trade.id" class="muted">已複製</span>
          <span v-else-if="copyErrorId === trade.id" class="error">複製失敗</span>
          <RowActions
            copyable
            @copy="copyTrade(trade)"
            @edit="emit('edit', trade)"
            @remove="emit('remove', trade)"
          />
        </td>
      </tr>
      <tr v-if="props.trades.length === 0">
        <td colspan="12" class="muted">沒有符合條件的交易</td>
      </tr>
    </tbody>
    <tfoot v-if="props.trades.length > 0">
      <tr>
        <td colspan="6">{{ props.trades.length }} 筆交易</td>
        <td class="num">{{ fmtMoney(totalCost) }}</td>
        <td colspan="5" class="muted">買入合計</td>
      </tr>
    </tfoot>
  </table>
</template>

<style scoped>
.sortable {
  cursor: pointer;
  user-select: none;
}
.note {
  max-width: 16rem;
  font-size: 0.8rem;
}
.row-actions {
  white-space: nowrap;
}
</style>

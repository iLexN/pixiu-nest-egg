<script setup lang="ts">
import { computed, watch } from 'vue'
import { api, type Market, type Stock, type Trade, type TradeType } from '../api'
import { fieldA11y } from '../a11y'
import FieldError from './FieldError.vue'
import DateInput from './DateInput.vue'
import { fmtMoney, fmtPrice, todayIso } from '../format'
import { useForm } from '../form'
import { numOrNull, strOrNull } from '../parse'

const props = defineProps<{
  market: Market
  stocks: Stock[]
  editing: Trade | null
}>()

const emit = defineEmits<{ saved: [Trade]; cancelled: [] }>()

interface FormState {
  code: string
  trade_type: TradeType
  trade_date: string
  shares: string
  unit_price: string
  total: string
  fee: string
  note: string
}

const isHk = computed(() => props.market === 'HK')

const { form, submit, reset, busy, error, uid } = useForm<FormState, Trade>(
  () => props.editing,
  (saved) => emit('saved', saved),
  {
    empty: () => ({
      code: props.stocks[0]?.code ?? '',
      trade_type: 'BUY',
      trade_date: todayIso(),
      shares: '',
      unit_price: '',
      total: '',
      fee: '',
      note: '',
    }),
    fromEntity: (trade) => ({
      code: trade.code,
      trade_type: trade.trade_type,
      trade_date: trade.trade_date,
      shares: String(trade.shares),
      unit_price: String(trade.unit_price),
      total: String(trade.total),
      fee: String(trade.fee),
      note: trade.note ?? '',
    }),
    save: async (form, editing) => {
      const shares = numOrNull(form.shares) ?? 0
      const unitPrice = numOrNull(form.unit_price) ?? 0
      const note = strOrNull(form.note)
      if (editing) {
        const stockId =
          props.stocks.find((stock) => stock.code === form.code)?.id ?? editing.stock_id
        return await api.updateTrade(editing.id, {
          stock_id: stockId,
          trade_type: form.trade_type,
          trade_date: form.trade_date,
          shares,
          unit_price: unitPrice,
          total: isHk.value ? numOrNull(form.total) : null,
          fee: isHk.value ? null : numOrNull(form.fee),
          input_mode: editing.input_mode,
          note,
        })
      }
      return await api.createTrade({
        market: props.market,
        code: form.code,
        trade_type: form.trade_type,
        trade_date: form.trade_date,
        shares,
        unit_price: unitPrice,
        total: isHk.value ? numOrNull(form.total) : null,
        fee: isHk.value ? null : numOrNull(form.fee),
        input_mode: isHk.value ? 'HK_TOTAL' : 'US_FEE',
        note,
      })
    },
  },
)

watch(
  () => props.stocks,
  (stocks) => {
    if (!stocks.some((stock) => stock.code === form.code)) {
      form.code = stocks[0]?.code ?? ''
    }
  },
)

watch(
  () => props.market,
  () => reset(),
)

const preview = computed(() => {
  const shares = numOrNull(form.shares)
  const unitPrice = numOrNull(form.unit_price)
  if (shares === null || unitPrice === null) return null

  if (isHk.value) {
    const total = numOrNull(form.total)
    if (total === null) return null
    return {
      fee: total - shares * unitPrice,
      total,
      unitInclFee: shares === 0 ? null : total / shares,
    }
  }
  const fee = numOrNull(form.fee)
  if (fee === null) return null
  const total = shares * unitPrice + fee
  return { fee, total, unitInclFee: shares === 0 ? null : total / shares }
})
</script>

<template>
  <form class="card form-card" @submit.prevent="submit">
    <h3>{{ props.editing ? `編輯交易 #${props.editing.id}` : '新增交易' }}</h3>

    <div class="form-grid">
      <div class="form-field">
        <label>
          股票代碼
          <select
            v-model="form.code"
            required
            v-bind="fieldA11y(error, 'code', `${uid}-code`)"
          >
            <option v-for="stock in props.stocks" :key="stock.id" :value="stock.code">
              {{ stock.code }}
            </option>
          </select>
        </label>
        <FieldError :id="`${uid}-code`" :error="error" field="code" />
      </div>

      <label>
        類別
        <select v-model="form.trade_type">
          <option value="BUY">買入</option>
          <option value="SELL">賣出</option>
        </select>
      </label>

      <div class="form-field">
        <label>
          日期
          <DateInput
            v-model="form.trade_date"
            required
            v-bind="fieldA11y(error, 'trade_date', `${uid}-trade-date`)"
          />
        </label>
        <FieldError :id="`${uid}-trade-date`" :error="error" field="trade_date" />
      </div>

      <div class="form-field">
        <label>
          股數
          <input
            v-model="form.shares"
            type="number"
            step="any"
            inputmode="decimal"
            required
            v-bind="fieldA11y(error, 'shares', `${uid}-shares`)"
          />
        </label>
        <FieldError :id="`${uid}-shares`" :error="error" field="shares" />
      </div>

      <div class="form-field">
        <label>
          單價
          <input
            v-model="form.unit_price"
            type="number"
            step="any"
            inputmode="decimal"
            required
            v-bind="fieldA11y(error, 'unit_price', `${uid}-unit-price`)"
          />
        </label>
        <FieldError :id="`${uid}-unit-price`" :error="error" field="unit_price" />
      </div>

      <div v-if="isHk" class="form-field">
        <label>
          買入總額（已含手續費）
          <input
            v-model="form.total"
            type="number"
            step="any"
            inputmode="decimal"
            required
            v-bind="fieldA11y(error, 'total', `${uid}-total`)"
          />
        </label>
        <FieldError :id="`${uid}-total`" :error="error" field="total" />
      </div>

      <div v-else class="form-field">
        <label>
          手續費
          <input
            v-model="form.fee"
            type="number"
            step="any"
            inputmode="decimal"
            required
            v-bind="fieldA11y(error, 'fee', `${uid}-fee`)"
          />
        </label>
        <FieldError :id="`${uid}-fee`" :error="error" field="fee" />
      </div>

      <label class="form-wide">
        備註
        <input v-model="form.note" type="text" placeholder="調整或負手續費時必填" />
      </label>
    </div>

    <p v-if="preview" class="form-preview">
      <span v-if="isHk">手續費 <strong>{{ fmtMoney(preview.fee) }}</strong></span>
      <span v-else>買入總額 <strong>{{ fmtMoney(preview.total) }}</strong></span>
      <span>平均單價（含手續費） <strong>{{ fmtPrice(preview.unitInclFee) }}</strong></span>
    </p>
    <p v-else class="form-preview muted">
      填入 股數、單價 及 {{ isHk ? 'buy total' : 'fee' }} 後顯示計算結果
    </p>

    <p v-if="error && error.fields.length === 0" class="error">{{ error.message }}</p>

    <div class="form-actions">
      <button type="submit" :disabled="busy">{{ props.editing ? '儲存' : '新增' }}</button>
      <button v-if="props.editing" type="button" class="secondary" @click="emit('cancelled')">
        取消
      </button>
    </div>
  </form>
</template>

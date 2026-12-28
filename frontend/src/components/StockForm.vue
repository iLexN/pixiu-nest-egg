<script setup lang="ts">
import { watch } from 'vue'
import { api, type Market, type Stock } from '../api'
import { fieldA11y } from '../a11y'
import FieldError from './FieldError.vue'
import { useForm } from '../form'
import { numOrNull, strOrNull } from '../parse'

const props = defineProps<{
  market: Market
  editing: Stock | null
}>()

const emit = defineEmits<{
  saved: [Stock]
  cancelled: []
}>()

interface FormState {
  code: string
  ticker: string
  exchange: string
  sector: string
  manual_price: string
  pe: string
  eps: string
  high52: string
  low52: string
  note: string
}

const { form, submit, reset, busy, error, uid } = useForm<FormState, Stock>(
  () => props.editing,
  (saved) => emit('saved', saved),
  {
    empty: () => ({
      code: '',
      ticker: '',
      exchange: '',
      sector: '',
      manual_price: '',
      pe: '',
      eps: '',
      high52: '',
      low52: '',
      note: '',
    }),
    fromEntity: (stock) => ({
      code: stock.code,
      ticker: stock.ticker ?? '',
      exchange: stock.exchange ?? '',
      sector: stock.sector ?? '',
      manual_price: stock.manual_price === null ? '' : String(stock.manual_price),
      pe: stock.pe === null ? '' : String(stock.pe),
      eps: stock.eps === null ? '' : String(stock.eps),
      high52: stock.high52 === null ? '' : String(stock.high52),
      low52: stock.low52 === null ? '' : String(stock.low52),
      note: stock.note ?? '',
    }),
    save: async (form, editing) => {
      const payload = {
        code: String(form.code).trim(),
        ticker: strOrNull(form.ticker),
        exchange: strOrNull(form.exchange),
        sector: strOrNull(form.sector),
        manual_price: numOrNull(form.manual_price),
        pe: numOrNull(form.pe),
        eps: numOrNull(form.eps),
        high52: numOrNull(form.high52),
        low52: numOrNull(form.low52),
        note: strOrNull(form.note),
      }
      return editing
        ? await api.updateStock(editing.id, payload)
        : await api.createStock({ market: props.market, ...payload })
    },
  },
)

watch(
  () => props.market,
  () => reset(),
)
</script>

<template>
  <form class="card form-card" @submit.prevent="submit">
    <h3>
      {{
        props.editing
          ? `編輯 ${props.editing.code}`
          : `新增${props.market === 'HK' ? '港股' : '美股'}股票`
      }}
    </h3>
    <div class="form-grid">
      <div class="form-field">
        <label>
          股票代碼
          <input
            v-model="form.code"
            type="text"
            required
            v-bind="fieldA11y(error, 'code', `${uid}-code`)"
          />
        </label>
        <FieldError :id="`${uid}-code`" :error="error" field="code" />
      </div>
      <label>
        Stock / ticker
        <input v-model="form.ticker" type="text" placeholder="0003 / VOO" />
      </label>
      <label>
        交易所
        <input v-model="form.exchange" type="text" placeholder="HKG / NYSE" />
      </label>
      <label>
        類別
        <input v-model="form.sector" type="text" placeholder="Utilities" />
      </label>
      <label>
        現價
        <input v-model="form.manual_price" type="number" step="any" />
      </label>
      <label>
        PE
        <input v-model="form.pe" type="number" step="any" />
      </label>
      <label>
        EPS
        <input v-model="form.eps" type="number" step="any" />
      </label>
      <label>
        52週高
        <input v-model="form.high52" type="number" step="any" />
      </label>
      <label>
        52週低
        <input v-model="form.low52" type="number" step="any" />
      </label>
      <label class="form-wide">
        備註
        <textarea v-model="form.note" rows="3"></textarea>
      </label>
    </div>
    <p v-if="error && error.fields.length === 0" class="error">{{ error.message }}</p>
    <div class="form-actions">
      <button type="submit" :disabled="busy">{{ props.editing ? '儲存' : '新增' }}</button>
      <button v-if="props.editing" type="button" class="secondary" @click="emit('cancelled')">
        取消
      </button>
    </div>
  </form>
</template>

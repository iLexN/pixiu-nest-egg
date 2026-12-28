<script setup lang="ts">
import { computed, watch } from 'vue'
import { api, type Dividend, type SummaryStock } from '../api'
import { fieldA11y } from '../a11y'
import FieldError from './FieldError.vue'
import DateInput from './DateInput.vue'
import { fmtMoney, fmtPrice, fmtShares, todayIso } from '../format'
import { useForm } from '../form'
import { numOrNull, strOrNull } from '../parse'

const props = defineProps<{
  stocks: SummaryStock[]
  editing: Dividend | null
}>()

const emit = defineEmits<{ saved: [Dividend]; cancelled: [] }>()

interface FormState {
  stock_id: number | null
  pay_date: string
  per_share: string
  estimated_amount: string
  received_amount: string
  gross_amount: string
  withholding_tax: string
  received_price: string
  note: string
  refresh_snapshots: boolean
}

function emptyState(): FormState {
  return {
    stock_id: props.stocks[0]?.id ?? null,
    pay_date: todayIso(),
    per_share: '',
    estimated_amount: '',
    received_amount: '',
    gross_amount: '',
    withholding_tax: '',
    received_price: '',
    note: '',
    refresh_snapshots: false,
  }
}

// Inputs can't show the stored f64 verbatim (e.g. 0.22557833333333335);
// trim to 6 decimals for display.
function toInput(value: number): string {
  return String(Number(value.toFixed(6)))
}

const { form, submit, busy, error, uid } = useForm<FormState, Dividend>(
  () => props.editing,
  (saved) => emit('saved', saved),
  {
    empty: emptyState,
    fromEntity: (dividend) => ({
      stock_id: dividend.stock_id,
      pay_date: dividend.pay_date,
      per_share: dividend.per_share === null ? '' : toInput(dividend.per_share),
      estimated_amount:
        dividend.estimated_amount === null ? '' : toInput(dividend.estimated_amount),
      received_amount:
        dividend.received_amount === null ? '' : toInput(dividend.received_amount),
      gross_amount:
        dividend.gross_amount === null && dividend.received_amount === null
          ? ''
          : toInput(dividend.gross_amount ?? dividend.received_amount ?? 0),
      withholding_tax:
        dividend.withholding_tax === null ? '' : toInput(dividend.withholding_tax),
      received_price:
        dividend.received_price === null ? '' : toInput(dividend.received_price),
      note: dividend.note ?? '',
      refresh_snapshots: false,
    }),
    save: async (form, editing) => {
      const payload = {
        pay_date: form.pay_date,
        per_share: numOrNull(form.per_share),
        estimated_amount: numOrNull(form.estimated_amount),
        note: strOrNull(form.note),
      }
      if (editing) {
        return await api.updateDividend(editing.id, {
          ...payload,
          // Receipt fields only appear when the record is already received.
          ...(editing.status === 'RECEIVED'
            ? editing.market === 'US'
              ? {
                  // A blank 派息 clears the receipt, like a blank 實收派息 on HK.
                  ...(numOrNull(form.gross_amount) === null
                    ? { received_amount: null }
                    : {
                        gross_amount: numOrNull(form.gross_amount),
                        withholding_tax: numOrNull(form.withholding_tax),
                      }),
                  received_price: numOrNull(form.received_price),
                }
              : {
                  received_amount: numOrNull(form.received_amount),
                  received_price: numOrNull(form.received_price),
                }
            : {}),
          refresh_snapshots: form.refresh_snapshots || undefined,
        })
      }
      return await api.createDividend({
        stock_id: form.stock_id ?? undefined,
        ...payload,
      })
    },
    onCreate: (form) => {
      const stockId = form.stock_id
      Object.assign(form, emptyState())
      form.stock_id = stockId
    },
  },
)

watch(
  () => props.stocks,
  (stocks) => {
    if (!stocks.some((stock) => stock.id === form.stock_id)) {
      form.stock_id = stocks[0]?.id ?? null
    }
  },
)

const selectedStock = computed(
  () => props.stocks.find((stock) => stock.id === form.stock_id) ?? null,
)

// When editing, the record's frozen snapshot is the denominator; for a new
// record the stock's current holdings approximate the snapshot the server
// will freeze at pay_date.
const snapshotShares = computed(
  () => props.editing?.shares_held ?? selectedStock.value?.shares_held,
)

// Non-authoritative hints only; the server freezes its own snapshot on save.
const preview = computed(() => {
  const perShare = numOrNull(form.per_share)
  const shares = snapshotShares.value
  if (perShare === null || shares === undefined) return null
  return perShare * shares
})

const perSharePreview = computed(() => {
  const amount = numOrNull(form.estimated_amount)
  const shares = snapshotShares.value
  if (amount === null || !shares) return null
  return amount / shares
})
</script>

<template>
  <form class="card form-card" @submit.prevent="submit">
    <h3>
      {{
        props.editing
          ? `編輯派息 ${props.editing.code}（${props.editing.pay_date}）`
          : '記錄派息'
      }}
    </h3>

    <div class="form-grid">
      <div class="form-field">
        <label>
          股票
          <select
            v-model="form.stock_id"
            :disabled="!!props.editing"
            required
            v-bind="fieldA11y(error, 'code', `${uid}-code`)"
          >
            <option v-for="stock in props.stocks" :key="stock.id" :value="stock.id">
              {{ stock.code }}
            </option>
          </select>
        </label>
        <FieldError :id="`${uid}-code`" :error="error" field="code" />
      </div>

      <div class="form-field">
        <label>
          派息日
          <DateInput
            v-model="form.pay_date"
            required
            v-bind="fieldA11y(error, 'pay_date', `${uid}-pay-date`)"
          />
        </label>
        <FieldError :id="`${uid}-pay-date`" :error="error" field="pay_date" />
      </div>

      <div class="form-field">
        <label>
          每股派息
          <input
            v-model="form.per_share"
            type="number"
            step="any"
            inputmode="decimal"
            :placeholder="perSharePreview === null ? '' : fmtPrice(perSharePreview)"
            v-bind="fieldA11y(error, 'per_share', `${uid}-per-share`)"
          />
        </label>
        <FieldError :id="`${uid}-per-share`" :error="error" field="per_share" />
      </div>

      <div class="form-field">
        <label>
          預期派息
          <input
            v-model="form.estimated_amount"
            type="number"
            step="any"
            inputmode="decimal"
            :placeholder="preview === null ? '' : fmtMoney(preview)"
            v-bind="fieldA11y(error, 'estimated_amount', `${uid}-estimated-amount`)"
          />
        </label>
        <FieldError :id="`${uid}-estimated-amount`" :error="error" field="estimated_amount" />
      </div>

      <template v-if="props.editing?.status === 'RECEIVED'">
        <template v-if="props.editing.market === 'US'">
          <div class="form-field">
            <label>
              派息
              <input
                v-model="form.gross_amount"
                type="number"
                step="any"
                inputmode="decimal"
                v-bind="fieldA11y(error, 'gross_amount', `${uid}-gross-amount`)"
              />
            </label>
            <FieldError :id="`${uid}-gross-amount`" :error="error" field="gross_amount" />
          </div>

          <div class="form-field">
            <label>
              Tax
              <input
                v-model="form.withholding_tax"
                type="number"
                step="any"
                inputmode="decimal"
                v-bind="fieldA11y(error, 'withholding_tax', `${uid}-withholding-tax`)"
              />
            </label>
            <FieldError :id="`${uid}-withholding-tax`" :error="error" field="withholding_tax" />
          </div>
        </template>

        <div v-else class="form-field">
          <label>
            實收派息
            <input
              v-model="form.received_amount"
              type="number"
              step="any"
              inputmode="decimal"
              v-bind="fieldA11y(error, 'received_amount', `${uid}-received-amount`)"
            />
          </label>
          <FieldError :id="`${uid}-received-amount`" :error="error" field="received_amount" />
        </div>

        <div class="form-field">
          <label>
            當時現價
            <input
              v-model="form.received_price"
              type="number"
              step="any"
              inputmode="decimal"
              v-bind="fieldA11y(error, 'received_price', `${uid}-received-price`)"
            />
          </label>
          <FieldError :id="`${uid}-received-price`" :error="error" field="received_price" />
        </div>
      </template>

      <label class="form-wide">
        note
        <input v-model="form.note" type="text" placeholder="匯率、手續費等假設" />
      </label>
    </div>

    <p v-if="preview !== null && form.estimated_amount === ''" class="form-preview">
      <span
        >預估 {{ fmtShares(snapshotShares) }} 股 →
        <strong>{{ fmtMoney(preview) }}</strong></span
      >
    </p>
    <p v-else-if="perSharePreview !== null && form.per_share === ''" class="form-preview">
      <span
        >{{ fmtMoney(numOrNull(form.estimated_amount)) }} ÷
        {{ fmtShares(snapshotShares) }} 股 → 每股
        <strong>{{ fmtPrice(perSharePreview) }}</strong></span
      >
    </p>
    <p v-else class="form-preview muted">填入 每股派息 或 預期派息</p>

    <label v-if="props.editing" class="form-checkbox">
      <input v-model="form.refresh_snapshots" type="checkbox" />
      依派息日重新計算 股數／總買入成本 快照
    </label>

    <p v-if="error && error.fields.length === 0" class="error">{{ error.message }}</p>

    <div class="form-actions">
      <button type="submit" :disabled="busy">{{ props.editing ? '儲存' : '新增' }}</button>
      <button v-if="props.editing" type="button" class="secondary" @click="emit('cancelled')">
        取消
      </button>
    </div>
  </form>
</template>

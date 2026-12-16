<script setup lang="ts">
import { computed, onMounted, reactive, ref, useId, watch } from 'vue'
import { api, isHkdBankAccount, type CashAccount, type Dividend } from '../api'
import { fieldA11y } from '../a11y'
import FieldError from './FieldError.vue'
import { fmtMoney } from '../format'
import { usePage } from '../page'

const props = defineProps<{
  dividend: Dividend
}>()

const emit = defineEmits<{ saved: [Dividend]; cancelled: [] }>()

interface FormState {
  received_amount: string
  gross_amount: string
  withholding_tax: string
  received_price: string
  also_update_price: boolean
  account_id: number | null
}

const form = reactive<FormState>({
  received_amount: '',
  gross_amount: '',
  withholding_tax: '',
  received_price: '',
  also_update_price: false,
  account_id: null,
})
const accounts = ref<CashAccount[]>([])

const { error, busy, reload, run } = usePage(async () => {
  accounts.value = await api.listCashAccounts()
  form.account_id =
    receiptAccounts.value.find((account) => account.is_default_receipt)?.id ?? null
})
const uid = useId()

/** Accounts of the dividend's currency: bank-only for HK (HKD receipts bank
 *  into a bank account); any USD account for US (the IBKR USD broker). */
const receiptAccounts = computed(() => {
  if (props.dividend.market === 'US') {
    return accounts.value.filter((account) => account.currency === 'USD')
  }
  return accounts.value.filter(isHkdBankAccount)
})

watch(
  () => props.dividend,
  (dividend) => {
    form.received_amount =
      dividend.estimated_amount === null ? '' : String(dividend.estimated_amount)
    form.gross_amount =
      dividend.estimated_amount === null ? '' : String(dividend.estimated_amount)
    form.withholding_tax = ''
    form.received_price = ''
    form.also_update_price = false
    form.account_id =
      receiptAccounts.value.find((account) => account.is_default_receipt)?.id ?? null
  },
  { immediate: true },
)

// v-model on type="number" casts to number, so accept both.
function num(value: string | number | null): number | null {
  const text = String(value ?? '').trim()
  if (text === '') return null
  const parsed = Number(text)
  return Number.isFinite(parsed) ? parsed : null
}

// Display-only preview: the backend computes the authoritative net amount.
const netPreview = computed(() => {
  const gross = num(form.gross_amount)
  if (gross === null) return null
  return gross - (num(form.withholding_tax) ?? 0)
})

function submit() {
  run(async () => {
    const receivedPrice = num(form.received_price)
    const saved = await api.updateDividend(
      props.dividend.id,
      props.dividend.market === 'US'
        ? {
            gross_amount: num(form.gross_amount),
            withholding_tax: num(form.withholding_tax),
            received_price: receivedPrice,
            ...(form.account_id === null
              ? { bank_in: false }
              : { account_id: form.account_id }),
          }
        : {
            received_amount: num(form.received_amount),
            received_price: receivedPrice,
            ...(form.account_id === null
              ? { bank_in: false }
              : { account_id: form.account_id }),
          },
    )
    // Opt-in: the receipt price is a snapshot on this record; updating the
    // stock's 現價 is a separate, possibly different-day decision.
    if (form.also_update_price && receivedPrice !== null) {
      await api.updateStock(props.dividend.stock_id, { manual_price: receivedPrice })
    }
    emit('saved', saved)
  }, { reload: false })
}

onMounted(reload)
</script>

<template>
  <form class="card receive-form" @submit.prevent="submit">
    <h3>收訖派息 {{ props.dividend.code }}（派息日 {{ props.dividend.pay_date }}）</h3>

    <div class="grid">
      <template v-if="props.dividend.market === 'US'">
        <div class="field">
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

        <div class="field">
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

      <div v-else class="field">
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

      <div class="field">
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
    </div>

    <label class="checkbox" style="flex-direction: column; align-items: stretch">
      存入活期
      <select v-model="form.account_id">
        <option :value="null">不存入</option>
        <option v-for="account in receiptAccounts" :key="account.id" :value="account.id">
          {{ account.label }}（{{ fmtMoney(account.amount) }}）
        </option>
      </select>
    </label>

    <label class="checkbox">
      <input v-model="form.also_update_price" type="checkbox" />
      同時更新 {{ props.dividend.code }} 現價
    </label>

    <p v-if="props.dividend.market === 'US' && netPreview !== null" class="muted">
      實收派息 ≈ {{ fmtMoney(netPreview) }}
    </p>

    <p v-if="props.dividend.estimated_amount !== null" class="muted">
      預期派息 {{ fmtMoney(props.dividend.estimated_amount) }}
    </p>

    <p v-if="error && error.fields.length === 0" class="error">{{ error.message }}</p>

    <div class="actions">
      <button type="submit" :disabled="busy">確認收訖</button>
      <button type="button" class="secondary" @click="emit('cancelled')">取消</button>
    </div>
  </form>
</template>

<style scoped>
.receive-form h3 {
  margin: 0 0 0.75rem;
}
.grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr));
  gap: 0.75rem;
}
label,
.field {
  display: flex;
  flex-direction: column;
  font-size: 0.85rem;
  gap: 0.25rem;
}
.field > label {
  display: contents;
  font-size: inherit;
}
.checkbox {
  flex-direction: row;
  align-items: center;
  margin-top: 0.75rem;
}
.actions {
  display: flex;
  gap: 0.5rem;
  margin-top: 0.75rem;
}
.muted {
  margin: 0.5rem 0 0;
}
</style>

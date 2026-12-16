<script setup lang="ts">
import { computed, onMounted, reactive, ref, useId, watch } from 'vue'
import { api, isHkdBankAccount, type CashAccount, type Deposit, type ForecastItem } from '../api'
import { fieldA11y } from '../a11y'
import FieldError from './FieldError.vue'
import DateInput from './DateInput.vue'
import { fmtMoney, todayIso } from '../format'
import { usePage } from '../page'

const props = defineProps<{
  editing: Deposit | null
  /** A 預測 plan being converted — saves go to the convert endpoint. */
  converting?: ForecastItem | null
}>()

const emit = defineEmits<{ saved: [Deposit]; cancelled: [] }>()

interface FormState {
  label: string
  bank: string
  principal: string
  rate: string
  interest: string
  start_date: string
  end_date: string
  note1: string
  note2: string
}

function emptyForm(): FormState {
  return {
    label: '',
    bank: '',
    principal: '',
    rate: '',
    interest: '',
    start_date: todayIso(),
    end_date: todayIso(),
    note1: '',
    note2: '',
  }
}

const form = reactive<FormState>(emptyForm())

// 扣自: the HKD bank accounts the principal can be debited from (create
// and convert only — an edit never re-syncs the stored debit).
const debitAccounts = ref<CashAccount[]>([])
const debitAccountId = ref<number | null>(null)
const debitTouched = ref(false)

// A form instance: the loader fetches the 扣自 accounts; `busy` gates submit.
const { error, busy, reload, run } = usePage(async () => {
  debitAccounts.value = (await api.listCashAccounts()).filter(isHkdBankAccount)
  if (!debitTouched.value) debitAccountId.value = defaultDebitAccount()
})
const uid = useId()

function defaultDebitAccount(): number | null {
  const labelled = (label: string) =>
    debitAccounts.value.find((account) => account.label === label)?.id ?? null
  const fallback = debitAccounts.value.find((account) => account.is_default_receipt)?.id ?? null
  if (form.bank === 'HS') return labelled('HS') ?? fallback
  if (form.bank === 'SC') return labelled('渣打') ?? fallback
  return fallback
}

watch(
  () => form.bank,
  () => {
    if (!debitTouched.value) debitAccountId.value = defaultDebitAccount()
  },
)

onMounted(reload)

watch(
  () => props.editing,
  (deposit) => {
    if (!deposit) {
      Object.assign(form, emptyForm())
      debitTouched.value = false
      debitAccountId.value = defaultDebitAccount()
      return
    }
    Object.assign(form, {
      label: deposit.label ?? '',
      bank: deposit.bank ?? '',
      principal: deposit.principal === null ? '' : String(deposit.principal),
      // Stored as a fraction; edited as a percent. A derived rate stays
      // blank so saving never stores it — it shows as the placeholder.
      rate: deposit.rate === null || deposit.rate_derived ? '' : String(deposit.rate * 100),
      interest: deposit.interest === null ? '' : String(deposit.interest),
      start_date: deposit.start_date ?? '',
      end_date: deposit.end_date,
      note1: deposit.note1 ?? '',
      note2: deposit.note2 ?? '',
    })
  },
  { immediate: true },
)

/** `YYYY-MM-01` (or `YYYY-MM`) → the month's last day as `YYYY-MM-DD`. */
function monthEnd(month: string): string {
  const [year, mon] = month.slice(0, 7).split('-').map(Number)
  return new Date(Date.UTC(year, mon, 0)).toISOString().slice(0, 10)
}

watch(
  () => props.converting,
  (item) => {
    if (!item) return
    const bank = item.kind === 'hs_deposit' ? 'HS' : item.kind === 'sc_deposit' ? 'SC' : ''
    Object.assign(form, {
      ...emptyForm(),
      bank,
      // Plans are stored negative (cash out); the deposit principal is −amount.
      principal: String(-item.amount),
      end_date: item.return_month ? monthEnd(item.return_month) : '',
      note1: item.note ?? '',
    })
  },
  { immediate: true },
)

function num(value: string | number | null): number | null {
  const text = String(value ?? '').trim()
  if (text === '') return null
  const parsed = Number(text)
  return Number.isFinite(parsed) ? parsed : null
}

const ratePlaceholder = computed(() =>
  props.editing?.rate_derived && props.editing.rate !== null
    ? `${(props.editing.rate * 100).toFixed(3)}（計算）`
    : '2.8',
)

const preview = computed(() => {
  const principal = num(form.principal)
  const interest = num(form.interest)
  if (principal === null && interest === null) return null
  return { total: (principal ?? 0) + (interest ?? 0) }
})

function submit() {
  run(async () => {
    // The form takes rate as a percent (2.8); the API stores the fraction.
    const ratePct = num(form.rate)
    const payload = {
      label: String(form.label).trim() === '' ? null : String(form.label).trim(),
      bank: String(form.bank).trim() === '' ? null : String(form.bank).trim(),
      principal: num(form.principal),
      rate: ratePct === null ? null : ratePct / 100,
      interest: num(form.interest),
      start_date: form.start_date === '' ? null : form.start_date,
      end_date: form.end_date,
      note1: String(form.note1).trim() === '' ? null : String(form.note1).trim(),
      note2: String(form.note2).trim() === '' ? null : String(form.note2).trim(),
      ...(props.editing ? {} : { debit_account_id: debitAccountId.value }),
    }
    const saved = props.editing
      ? await api.updateDeposit(props.editing.id, payload)
      : props.converting
        ? await api.convertForecastItem(props.converting.id, payload)
        : await api.createDeposit(payload)
    if (!props.editing && !props.converting) {
      debitTouched.value = false
      Object.assign(form, emptyForm())
    }
    emit('saved', saved)
  }, { reload: false })
}
</script>

<template>
  <form class="card deposit-form" @submit.prevent="submit">
    <h3>
      {{
        props.editing
          ? `編輯定期 ${props.editing.label ?? `#${props.editing.id}`}`
          : props.converting
            ? '轉為定期 — 預測計劃'
            : '新增定期'
      }}
    </h3>

    <div class="grid">
      <div class="field">
        <label>
          id
          <input
            v-model="form.label"
            type="text"
            placeholder="SC-9632"
            v-bind="fieldA11y(error, 'label', `${uid}-label`)"
          />
        </label>
        <FieldError :id="`${uid}-label`" :error="error" field="label" />
      </div>

      <label>
        銀行
        <input v-model="form.bank" type="text" list="bank-codes" placeholder="SC" />
        <datalist id="bank-codes">
          <option value="SC">渣打</option>
          <option value="HS">恒生</option>
        </datalist>
      </label>

      <div class="field">
        <label>
          本金
          <input
            v-model="form.principal"
            type="number"
            step="any"
            inputmode="decimal"
            v-bind="fieldA11y(error, 'principal', `${uid}-principal`)"
          />
        </label>
        <FieldError :id="`${uid}-principal`" :error="error" field="principal" />
      </div>

      <div class="field">
        <label>
          rate（%）
          <input
            v-model="form.rate"
            type="number"
            step="any"
            inputmode="decimal"
            :placeholder="ratePlaceholder"
            v-bind="fieldA11y(error, 'rate', `${uid}-rate`)"
          />
        </label>
        <FieldError :id="`${uid}-rate`" :error="error" field="rate" />
      </div>

      <div class="field">
        <label>
          利息
          <input
            v-model="form.interest"
            type="number"
            step="any"
            inputmode="decimal"
            v-bind="fieldA11y(error, 'interest', `${uid}-interest`)"
          />
        </label>
        <FieldError :id="`${uid}-interest`" :error="error" field="interest" />
      </div>

      <div v-if="!props.editing" class="field">
        <label>
          扣自
          <select
            v-model="debitAccountId"
            v-bind="fieldA11y(error, 'debit_account_id', `${uid}-debit-account`)"
            @change="debitTouched = true"
          >
            <option :value="null">不扣活期</option>
            <option v-for="account in debitAccounts" :key="account.id" :value="account.id">
              {{ account.label }}（{{ fmtMoney(account.amount) }}）
            </option>
          </select>
        </label>
        <FieldError :id="`${uid}-debit-account`" :error="error" field="debit_account_id" />
      </div>

      <div class="field">
        <label>
          開始日
          <DateInput
            v-model="form.start_date"
            v-bind="fieldA11y(error, 'start_date', `${uid}-start-date`)"
          />
        </label>
        <FieldError :id="`${uid}-start-date`" :error="error" field="start_date" />
      </div>

      <div class="field">
        <label>
          end date
          <DateInput
            v-model="form.end_date"
            required
            v-bind="fieldA11y(error, 'end_date', `${uid}-end-date`)"
          />
        </label>
        <FieldError :id="`${uid}-end-date`" :error="error" field="end_date" />
      </div>

      <label>
        note1
        <input v-model="form.note1" type="text" />
      </label>

      <label class="wide">
        note2
        <textarea v-model="form.note2" rows="4" placeholder="分段利率等備註"></textarea>
      </label>
    </div>

    <p v-if="preview" class="preview">
      <span>total（本金 + 利息） <strong>{{ fmtMoney(preview.total) }}</strong></span>
    </p>
    <p v-else class="preview muted">填入 input 或 利息 後顯示 total</p>

    <p v-if="error && error.fields.length === 0" class="error">{{ error.message }}</p>

    <div class="actions">
      <button type="submit" :disabled="busy">{{ props.editing ? '儲存' : '新增' }}</button>
      <button
        v-if="props.editing || props.converting"
        type="button"
        class="secondary"
        @click="emit('cancelled')"
      >
        取消
      </button>
    </div>
  </form>
</template>

<style scoped>
.deposit-form h3 {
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
.wide {
  grid-column: 1 / -1;
}
textarea {
  font: inherit;
  resize: vertical;
}
.preview {
  display: flex;
  flex-wrap: wrap;
  gap: 1.5rem;
  margin: 0.75rem 0 0;
  font-size: 0.9rem;
}
.actions {
  display: flex;
  gap: 0.5rem;
  margin-top: 0.75rem;
}
</style>

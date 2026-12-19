<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { api, type MpfAccount, type MpfHistoryRow } from '../api'
import { fmtMoney, fmtPercent, signClass } from '../format'
import { usePage } from '../page'

const accounts = ref<MpfAccount[]>([])
const history = ref<MpfHistoryRow[]>([])
const historyYears = ref<number[]>([])
const selectedYear = ref<number>(new Date().getFullYear())
const selectedAccountId = ref<number | null>(null)

async function fetchHistory() {
  history.value = await api.mpfHistory({
    year: selectedYear.value,
    account_id: selectedAccountId.value,
  })
}

const { message, error, reload, run } = usePage(async () => {
  const overview = await api.mpfOverview()
  selectedYear.value = Number(overview.today.slice(0, 4))
  historyYears.value = overview.history_years
  accounts.value = overview.accounts
  await fetchHistory()
})

function loadHistory() {
  run(fetchHistory, { reload: false })
}

const accountLabel = computed(() => {
  const map = new Map<number, string>()
  for (const account of accounts.value) map.set(account.id, account.label)
  return map
})

function removeHistory(id: number) {
  run(
    async () => {
      await api.deleteMpfHistory(id)
      await fetchHistory()
    },
    { confirm: '刪除這筆記錄？上月/最高數字會重新計算。', reload: false },
  )
}

onMounted(reload)
</script>

<template>
  <section>
    <div class="card">
      <h3>
        記錄
        <select v-model="selectedAccountId" class="year-filter" @change="loadHistory">
          <option :value="null">全部帳戶</option>
          <option v-for="account in accounts" :key="account.id" :value="account.id">
            {{ account.label }}
          </option>
        </select>
        <select v-model="selectedYear" class="year-filter" @change="loadHistory">
          <option v-for="year in historyYears" :key="year" :value="year">
            {{ year }}
          </option>
        </select>
      </h3>
      <table>
        <caption class="visually-hidden">記錄</caption>
        <thead>
          <tr>
            <th scope="col">日期</th>
            <th scope="col">帳戶</th>
            <th scope="col" class="num">總供款額</th>
            <th scope="col" class="num">帳戶結存</th>
            <th scope="col" class="num">回報率</th>
            <th scope="col" class="num">淨收益</th>
            <th scope="col"></th>
            <th scope="col"></th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="row in history" :key="row.id">
            <td>{{ row.recorded_on }}</td>
            <td>{{ accountLabel.get(row.account_id) ?? `#${row.account_id}` }}</td>
            <td class="num">{{ fmtMoney(row.contributions) }}</td>
            <td class="num">{{ fmtMoney(row.balance) }}</td>
            <td class="num" :class="signClass(row.rate)">{{ fmtPercent(row.rate) }}</td>
            <td class="num" :class="signClass(row.gain)">{{ fmtMoney(row.gain) }}</td>
            <td><span v-if="row.synthetic" class="muted">月末補記</span></td>
            <td class="row-actions">
              <button type="button" class="link danger" @click="removeHistory(row.id)">
                刪除
              </button>
            </td>
          </tr>
          <tr v-if="history.length === 0">
            <td colspan="8" class="muted">沒有記錄</td>
          </tr>
        </tbody>
      </table>
    </div>

    <p v-if="message" class="ok">{{ message }}</p>
    <p v-if="error" class="error">{{ error?.message }}</p>
  </section>
</template>

<style scoped>
h3 {
  margin: 0 0 0.75rem;
  display: flex;
  align-items: center;
  gap: 0.75rem;
}
.year-filter {
  font-size: 0.8rem;
  font-weight: normal;
}
</style>

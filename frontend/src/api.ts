import type { components, operations } from './api-types'
import { OP_PATHS } from './api-paths'

type S = components['schemas']

export type SummaryStock = S['StockRow']

/** The PATCH/freeze response: the snapshot row keyed by market + year. */
export type YearSnapshotRow = S['YearSnapshot']

export type YearlySummary = S['YearlyResponse']

export interface TradeFilters {
  market?: Market
  stock_id?: number
  code?: string
  from?: string
  to?: string
  order?: 'asc' | 'desc'
}

export type ReceiveDepositBody = S['ReceiveDeposit']

export type DepositSummary = S['DepositSummaryResponse']

export interface DepositFilters {
  status?: 'active' | 'ended'
  year?: number
  order?: 'asc' | 'desc'
}

export type ReceiveFamilyDepositBody = S['ReceiveFamilyDeposit']

export interface FamilyDepositFilters {
  status?: 'active' | 'ended'
  holder?: string
  year?: number
  order?: 'asc' | 'desc'
}

export type DividendSummary = S['DividendSummaryResponse']

export interface DividendFilters {
  market?: Market
  stock_id?: number
  status?: 'pending' | 'received'
  year?: number
  order?: 'asc' | 'desc'
}

export interface MpfHistoryFilters {
  year: number
  account_id?: number | null
}

export type ReceiveBondBody = S['ReceiveBond']

export type BondSummary = S['BondSummaryResponse']

export type MpfOverview = S['MpfResponse']

export type AiaPolicyWithEvents = S['PolicyWithEvents']

export type AiaSummary = S['AiaSummaryResponse']

export type MonthDetail = S['MonthDetailResponse']

export type AssessmentResponse = S['AssessmentResponse']

export type Assessment = S['Assessment']

export type MonthSummary = S['MonthSummaryResponse']

export type Market = S['Market']
export type TradeType = S['TradeType']
export type InputMode = S['InputMode']
export type Currency = S['Currency']
export type CashRole = S['CashRole']
export type CashAccount = S['CashAccount']
export type FxRate = S['FxRate']
export type FxRateEntry = S['FxRateEntry']
export type NewCashAccount = S['NewCashAccount']
export type CashAccountPatch = S['CashAccountPatch']
export type NewCashMove = S['NewCashMove']
export type FieldError = S['FieldError']
export type Stock = S['Stock']
export type Trade = S['Trade']
export type SectorRollup = S['SectorRollup']
export type MarketTotals = S['MarketTotals']
export type MarketFigures = S['MarketFigures']
export type SummaryResponse = S['SummaryResponse']
export type YearSnapshot = S['YearSnapshot']
export type YearRow = S['YearRow']
export type YearlyPatch = S['YearlyPatch']
export type YearReviewRecord = S['YearReviewRecord']
export type YearReviewLedger = S['YearReviewLedger']
export type YearReviewInvestment = S['YearReviewInvestment']
export type YearReviewAssets = S['YearReviewAssets']
export type YearReviewRow = S['YearReviewRow']
export type YearReviewResponse = S['YearReviewResponse']
export type YearReviewPatch = S['YearReviewPatch']
export type NewStock = S['NewStock']
export type StockPatch = S['StockPatch']
export type NewTrade = S['NewTrade']
export type TradePatch = S['TradePatch']
export type PriceUpdate = S['PriceUpdate']
export type InvalidPriceEntry = S['InvalidPriceEntry']
export type PriceReport = S['PriceReport']
export type DepositStatus = S['DepositStatus']
export type Deposit = S['Deposit']
export type NewDeposit = S['NewDeposit']
export type DepositPatch = S['DepositPatch']
export type ActiveMonthBucket = S['ActiveMonthBucket']
export type BankRollup = S['BankRollup']
export type YearMonthRow = S['YearMonthRow']
export type YearRollup = S['YearRollup']
export type FamilyDeposit = S['FamilyDeposit']
export type NewFamilyDeposit = S['NewFamilyDeposit']
export type FamilyDepositPatch = S['FamilyDepositPatch']
export type FamilyHolderSummary = S['FamilyHolderSummary']
export type FamilyDepositSummary = S['FamilyDepositSummary']
export type DividendStatus = S['DividendStatus']
export type Dividend = S['Dividend']
export type NewDividend = S['NewDividend']
export type DividendPatch = S['DividendPatch']
export type DividendStockTotal = S['DividendStockTotal']
export type DividendYearRollup = S['DividendYearRollup']
export type BondStatus = S['BondStatus']
export type CouponStatus = S['CouponStatus']
export type Bond = S['Bond']
export type NewBond = S['NewBond']
export type BondPatch = S['BondPatch']
export type BondCoupon = S['BondCoupon']
export type NewBondCoupon = S['NewBondCoupon']
export type BondCouponPatch = S['BondCouponPatch']
export type BondWithCoupons = S['BondWithCoupons']
export type UpcomingCoupon = S['UpcomingCoupon']
export type MpfFigures = S['MpfFigures']
export type MpfAccount = S['MpfAccount']
export type MpfHistoryRow = S['MpfHistoryRow']
export type MpfTotals = S['MpfTotals']
export type NewMpfAccount = S['NewMpfAccount']
export type MpfAccountPatch = S['MpfAccountPatch']
export type AiaEventKind = S['AiaEventKind']
export type AiaPolicy = S['AiaPolicy']
export type NewAiaPolicy = S['NewAiaPolicy']
export type AiaPolicyPatch = S['AiaPolicyPatch']
export type AiaEvent = S['AiaEvent']
export type NewAiaEvent = S['NewAiaEvent']
export type AiaTotals = S['AiaTotals']
export type MonthItemCategory = S['MonthItemCategory']
export type ManualAssetLiquidity = S['ManualAssetLiquidity']
export type MonthStat = S['MonthStat']
export type MonthItem = S['MonthItem']
export type MonthSuggestion = S['MonthSuggestion']
export type InterestComponent = S['InterestComponent']
export type MonthYearSummary = S['MonthYearSummary']
export type MonthRunningAverages = S['MonthRunningAverages']
export type PoolTotals = S['PoolTotals']
export type AppSettings = S['AppSettings']
export type PoolRate = S['PoolRate']
export type MonthStatPatch = S['MonthStatPatch']
export type NewMonthItem = S['NewMonthItem']
export type MonthItemPatch = S['MonthItemPatch']
export type AppSettingsPatch = S['AppSettingsPatch']
export type ForecastItemKind = S['ForecastItemKind']
export type ForecastItem = S['ForecastItem']
export type NewForecastItem = S['NewForecastItem']
export type ForecastItemPatch = S['ForecastItemPatch']
export type ForecastPlacement = S['ForecastPlacement']
export type ForecastTrade = S['ForecastTrade']
export type ForecastCell = S['ForecastCell']
export type ForecastMonth = S['ForecastMonth']
export type ForecastResponse = S['ForecastResponse']
export type ManualAsset = S['ManualAsset']
export type NewManualAsset = S['NewManualAsset']
export type ManualAssetPatch = S['ManualAssetPatch']
export type IbkrBlock = S['IbkrBlock']
export type IbkrPatch = S['IbkrPatch']
export type ForecastIbkrTransfer = S['ForecastIbkrTransfer']
export type IbkrTransfer = S['IbkrTransfer']
export type NewIbkrTransfer = S['NewIbkrTransfer']
export type OverviewAssetRow = S['OverviewAssetRow']
export type SemiLiquid = S['SemiLiquid']
export type TwelveMonthAverages = S['TwelveMonthAverages']
export type InvestTargetRow = S['InvestTargetRow']
export type InvestTargets = S['InvestTargets']
export type LiquidityTiers = S['LiquidityTiers']
export type MoneyMaster = S['MoneyMaster']
export type GoalMilestone = S['GoalMilestone']
export type FormulaGoal = S['FormulaGoal']
export type OverviewGoals = S['OverviewGoals']
export type OverviewResponse = S['OverviewResponse']

export class ApiError extends Error {
  status: number
  fields: FieldError[]

  constructor(status: number, message: string, fields: FieldError[]) {
    super(message)
    this.name = 'ApiError'
    this.status = status
    this.fields = fields
  }

  fieldMessage(field: string): string | undefined {
    return this.fields.find((f) => f.field === field)?.message
  }
}

/** Re-wrap a non-ApiError so form components treat every failure the same;
 * status 0 marks a transport/non-API failure. */
export function toApiError(err: unknown): ApiError {
  return err instanceof ApiError
    ? err
    : new ApiError(0, (err as Error).message ?? 'request failed', [])
}

/** HKD `bank` accounts — the only 存入活期 targets and the only 扣自 / 轉入 /
 *  調撥 sources; cards and the IBKR HKD broker never qualify. */
export function isHkdBankAccount(account: CashAccount): boolean {
  return account.currency === 'HKD' && account.role === 'bank'
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`/api${path}`, {
    headers: init?.body ? { 'content-type': 'application/json' } : undefined,
    ...init,
  })
  if (response.status === 204) {
    return undefined as T
  }
  const text = await response.text()
  // The proxy can answer with an HTML error page when the backend is down;
  // don't let a parse failure mask the real HTTP status.
  let body: unknown = null
  try {
    body = text ? JSON.parse(text) : null
  } catch {
    /* non-JSON body */
  }
  if (!response.ok) {
    const payload = (body ?? {}) as { message?: string; fields?: FieldError[] }
    throw new ApiError(
      response.status,
      payload.message ?? `request failed with status ${response.status}`,
      payload.fields ?? [],
    )
  }
  return body as T
}

function queryString(
  filters: Record<string, string | number | null | undefined>,
): string {
  const params = new URLSearchParams()
  for (const [key, value] of Object.entries(filters)) {
    if (value !== undefined && value !== null && value !== '') {
      params.set(key, String(value))
    }
  }
  const query = params.toString()
  return query ? `?${query}` : ''
}

type OpParam<K extends keyof operations, F extends 'path' | 'query'> =
  operations[K]['parameters'] extends Partial<Record<F, infer P>> ? P : never

type OpBody<K extends keyof operations> =
  operations[K] extends {
    requestBody?: { content: { 'application/json': infer B } }
  }
    ? B
    : never

type OpData<K extends keyof operations> =
  operations[K] extends { responses: infer R }
    ? R extends { 200: { content: { 'application/json': infer B } } }
      ? B
      : R extends { 201: { content: { 'application/json': infer B } } }
        ? B
        : void
    : never

/** The typed endpoint call: `key` names the OpenAPI operation, `OP_PATHS`
 * (generated) supplies path + method, and `operations[K]` types the
 * arguments and the returned JSON. */
function call<K extends keyof operations>(
  key: K,
  args?: { path?: OpParam<K, 'path'>; query?: OpParam<K, 'query'>; body?: OpBody<K> },
): Promise<OpData<K>> {
  const { path, method } = OP_PATHS[key]
  let url = path
  for (const [name, value] of Object.entries(args?.path ?? {})) {
    url = url.replace(`{${name}}`, encodeURIComponent(String(value)))
  }
  if (args?.query) {
    url += queryString(args.query as Record<string, string | number | null | undefined>)
  }
  return request(url, {
    method,
    body: args?.body !== undefined ? JSON.stringify(args.body) : undefined,
  })
}

export const api = {
  listStocks(market?: Market): Promise<Stock[]> {
    return call('stocks_list', { query: { market } })
  },
  createStock(stock: NewStock): Promise<Stock> {
    return call('stocks_create', { body: stock })
  },
  updateStock(id: number, patch: StockPatch): Promise<Stock> {
    return call('stocks_update', { path: { id }, body: patch })
  },
  deleteStock(id: number): Promise<void> {
    return call('stocks_remove', { path: { id } })
  },
  /** 更新現價: fetch the latest Yahoo price for every stock in the market. */
  fetchPrices(market: Market): Promise<PriceReport> {
    return call('stocks_fetch_prices', { body: { market } })
  },
  reorderStocks(market: Market, stockIds: number[]): Promise<Stock[]> {
    return call('stocks_reorder', { body: { market, stock_ids: stockIds } })
  },
  listTrades(filters: TradeFilters = {}): Promise<Trade[]> {
    return call('trades_list', { query: { ...filters } })
  },
  createTrade(trade: NewTrade): Promise<Trade> {
    return call('trades_create', { body: trade })
  },
  updateTrade(id: number, patch: TradePatch): Promise<Trade> {
    return call('trades_update', { path: { id }, body: patch })
  },
  deleteTrade(id: number): Promise<void> {
    return call('trades_remove', { path: { id } })
  },
  summary(market: Market): Promise<SummaryResponse> {
    return call('summary_show', { query: { market } })
  },
  yearlySummary(market: Market): Promise<YearlySummary> {
    return call('yearly_list', { query: { market } })
  },
  updateYearly(market: Market, year: number, patch: YearlyPatch): Promise<YearSnapshotRow> {
    return call('yearly_update', { path: { market, year }, body: patch })
  },
  freezeYearly(market: Market, year: number): Promise<YearSnapshotRow> {
    return call('yearly_freeze', { path: { market, year } })
  },
  yearReview(): Promise<YearReviewResponse> {
    return call('year_review_list')
  },
  updateYearReview(year: number, patch: YearReviewPatch): Promise<YearReviewRow> {
    return call('year_review_update', { path: { year }, body: patch })
  },
  listDeposits(filters: DepositFilters = {}): Promise<Deposit[]> {
    return call('deposits_list', { query: { ...filters } })
  },
  createDeposit(deposit: NewDeposit): Promise<Deposit> {
    return call('deposits_create', { body: deposit })
  },
  updateDeposit(id: number, patch: DepositPatch): Promise<Deposit> {
    return call('deposits_update', { path: { id }, body: patch })
  },
  deleteDeposit(id: number): Promise<void> {
    return call('deposits_remove', { path: { id } })
  },
  /** 收訖: mark received, optionally credit principal+interest to a cash
   * manual asset, and record the month's dep-end adjustment item. */
  receiveDeposit(id: number, body: ReceiveDepositBody = {}): Promise<Deposit> {
    return call('deposits_receive', { path: { id }, body })
  },
  depositSummary(): Promise<DepositSummary> {
    return call('deposits_summary')
  },
  listFamilyDeposits(filters: FamilyDepositFilters = {}): Promise<FamilyDeposit[]> {
    return call('family_list', { query: { ...filters } })
  },
  createFamilyDeposit(deposit: NewFamilyDeposit): Promise<FamilyDeposit> {
    return call('family_create', { body: deposit })
  },
  updateFamilyDeposit(id: number, patch: FamilyDepositPatch): Promise<FamilyDeposit> {
    return call('family_update', { path: { id }, body: patch })
  },
  deleteFamilyDeposit(id: number): Promise<void> {
    return call('family_remove', { path: { id } })
  },
  /** 收訖: mark received and optionally correct the interest. Unlike 定期,
   * no cash row is credited and no month item is recorded. */
  receiveFamilyDeposit(
    id: number,
    body: ReceiveFamilyDepositBody = {},
  ): Promise<FamilyDeposit> {
    return call('family_receive', { path: { id }, body })
  },
  familyDepositSummary(): Promise<FamilyDepositSummary> {
    return call('family_summary')
  },
  /** The per-holder free-text note; `null`/empty clears it. */
  updateFamilyHolderNote(
    holder: string,
    note: string | null,
  ): Promise<{ holder: string; note: string | null }> {
    return call('family_update_note', { path: { holder }, body: { note } })
  },
  listDividends(filters: DividendFilters = {}): Promise<Dividend[]> {
    return call('dividends_list', { query: { ...filters } })
  },
  createDividend(dividend: NewDividend): Promise<Dividend> {
    return call('dividends_create', { body: dividend })
  },
  updateDividend(id: number, patch: DividendPatch): Promise<Dividend> {
    return call('dividends_update', { path: { id }, body: patch })
  },
  deleteDividend(id: number): Promise<void> {
    return call('dividends_remove', { path: { id } })
  },
  dividendSummary(market: Market): Promise<DividendSummary> {
    return call('dividends_summary', { query: { market } })
  },
  listBonds(status?: 'active' | 'matured'): Promise<Bond[]> {
    return call('bonds_list', { query: { status } })
  },
  createBond(bond: NewBond): Promise<Bond> {
    return call('bonds_create', { body: bond })
  },
  updateBond(id: number, patch: BondPatch): Promise<Bond> {
    return call('bonds_update', { path: { id }, body: patch })
  },
  deleteBond(id: number): Promise<void> {
    return call('bonds_remove', { path: { id } })
  },
  /** 收訖 the principal return: mark received, optionally credit the principal
   * to a cash manual asset, and record the maturity month's bond-end item. */
  receiveBond(id: number, body: ReceiveBondBody = {}): Promise<Bond> {
    return call('bonds_receive', { path: { id }, body })
  },
  bondSummary(): Promise<BondSummary> {
    return call('bonds_summary')
  },
  listCoupons(bondId?: number): Promise<BondCoupon[]> {
    return call('bonds_list_coupons', { query: { bond_id: bondId } })
  },
  createCoupon(coupon: NewBondCoupon): Promise<BondCoupon> {
    return call('bonds_create_coupon', { body: coupon })
  },
  updateCoupon(id: number, patch: BondCouponPatch): Promise<BondCoupon> {
    return call('bonds_update_coupon', { path: { id }, body: patch })
  },
  deleteCoupon(id: number): Promise<void> {
    return call('bonds_remove_coupon', { path: { id } })
  },
  mpfOverview(): Promise<MpfOverview> {
    return call('mpf_overview')
  },
  mpfHistory(filters: MpfHistoryFilters): Promise<MpfHistoryRow[]> {
    return call('mpf_history', { query: { ...filters } })
  },
  createMpfAccount(account: NewMpfAccount): Promise<MpfAccount> {
    return call('mpf_create', { body: account })
  },
  updateMpfAccount(id: number, patch: MpfAccountPatch): Promise<MpfAccount> {
    return call('mpf_update', { path: { id }, body: patch })
  },
  deleteMpfAccount(id: number): Promise<void> {
    return call('mpf_remove', { path: { id } })
  },
  updateMpfNote(note: string | null): Promise<{ note: string | null }> {
    return call('mpf_update_note', { body: { note } })
  },
  deleteMpfHistory(id: number): Promise<void> {
    return call('mpf_remove_history', { path: { id } })
  },
  aiaSummary(): Promise<AiaSummary> {
    return call('aia_summary')
  },
  createAiaPolicy(policy: NewAiaPolicy): Promise<AiaPolicy> {
    return call('aia_create', { body: policy })
  },
  updateAiaPolicy(id: number, patch: AiaPolicyPatch): Promise<AiaPolicy> {
    return call('aia_update', { path: { id }, body: patch })
  },
  deleteAiaPolicy(id: number): Promise<void> {
    return call('aia_remove', { path: { id } })
  },
  updateAiaNote(note: string | null): Promise<{ note: string | null }> {
    return call('aia_update_note', { body: { note } })
  },
  listAiaEvents(policyId?: number): Promise<AiaEvent[]> {
    return call('aia_list_events', { query: { policy_id: policyId } })
  },
  createAiaEvent(event: NewAiaEvent): Promise<AiaEvent> {
    return call('aia_create_event', { body: event })
  },
  deleteAiaEvent(id: number): Promise<void> {
    return call('aia_remove_event', { path: { id } })
  },

  listMonths(year?: number): Promise<MonthStat[]> {
    return call('months_list', { query: { year } })
  },
  monthSummary(): Promise<MonthSummary> {
    return call('months_summary')
  },
  monthDetail(ym: string): Promise<MonthDetail> {
    return call('months_show', { path: { ym } })
  },
  patchMonth(ym: string, patch: MonthStatPatch): Promise<MonthStat> {
    return call('months_upsert', { path: { ym }, body: patch })
  },
  deleteMonth(ym: string): Promise<void> {
    return call('months_remove', { path: { ym } })
  },
  createMonthItem(ym: string, item: NewMonthItem): Promise<MonthItem> {
    return call('months_create_item', { path: { ym }, body: item })
  },
  updateMonthItem(id: number, patch: MonthItemPatch): Promise<MonthItem> {
    return call('months_update_item', { path: { id }, body: patch })
  },
  deleteMonthItem(id: number): Promise<void> {
    return call('months_remove_item', { path: { id } })
  },
  dismissMonthItem(ym: string, autoKey: string): Promise<void> {
    return call('months_dismiss_item', { path: { ym }, body: { auto_key: autoKey } })
  },
  undismissMonthItem(ym: string, autoKey: string): Promise<void> {
    return call('months_undismiss_item', { path: { ym }, body: { auto_key: autoKey } })
  },
  getSettings(): Promise<AppSettings> {
    return call('settings_get')
  },
  updateSettings(patch: AppSettingsPatch): Promise<AppSettings> {
    return call('settings_update', { body: patch })
  },
  listCashAccounts(): Promise<CashAccount[]> {
    return call('cash_accounts_list')
  },
  createCashAccount(account: NewCashAccount): Promise<CashAccount> {
    return call('cash_accounts_create', { body: account })
  },
  updateCashAccount(id: number, patch: CashAccountPatch): Promise<CashAccount> {
    return call('cash_accounts_update', { path: { id }, body: patch })
  },
  deleteCashAccount(id: number): Promise<void> {
    return call('cash_accounts_remove', { path: { id } })
  },
  /** 活期調撥: both accounts after the move, source first. */
  cashMove(body: NewCashMove): Promise<CashAccount[]> {
    return call('cash_accounts_move', { body })
  },
  listFxRates(): Promise<FxRate[]> {
    return call('fx_list')
  },
  /** A number stores the rate; `null` clears it so HKD totals drop out. */
  updateFxRate(currency: Currency, rate: number | null): Promise<FxRateEntry> {
    return call('fx_update', { path: { currency }, body: { rate } })
  },
  listManualAssets(): Promise<ManualAsset[]> {
    return call('manual_assets_list')
  },
  createManualAsset(asset: NewManualAsset): Promise<ManualAsset> {
    return call('manual_assets_create', { body: asset })
  },
  updateManualAsset(id: number, patch: ManualAssetPatch): Promise<ManualAsset> {
    return call('manual_assets_update', { path: { id }, body: patch })
  },
  deleteManualAsset(id: number): Promise<void> {
    return call('manual_assets_remove', { path: { id } })
  },
  overview(): Promise<OverviewResponse> {
    return call('overview_overview')
  },
  forecast(): Promise<ForecastResponse> {
    return call('forecast_forecast')
  },
  /** GET /api/assessment — the fired 評估 cards in display order. */
  assessment(): Promise<AssessmentResponse> {
    return call('assessment')
  },
  createForecastItem(ym: string, item: NewForecastItem): Promise<ForecastItem> {
    return call('forecast_create_item', { path: { ym }, body: item })
  },
  updateForecastItem(id: number, patch: ForecastItemPatch): Promise<ForecastItem> {
    return call('forecast_update_item', { path: { id }, body: patch })
  },
  deleteForecastItem(id: number): Promise<void> {
    return call('forecast_remove_item', { path: { id } })
  },
  /** 轉為定期: create the deposit and consume the plan in one transaction. */
  convertForecastItem(id: number, deposit: NewDeposit): Promise<Deposit> {
    return call('forecast_convert', { path: { id }, body: deposit })
  },
  ibkr(): Promise<IbkrBlock> {
    return call('overview_ibkr')
  },
  updateIbkr(patch: IbkrPatch): Promise<IbkrBlock> {
    return call('overview_update_ibkr', { body: patch })
  },
  listIbkrTransfers(): Promise<IbkrTransfer[]> {
    return call('overview_list_ibkr_transfers')
  },
  createIbkrTransfer(body: NewIbkrTransfer): Promise<IbkrTransfer> {
    return call('overview_create_ibkr_transfer', { body })
  },
  deleteIbkrTransfer(id: number): Promise<void> {
    return call('overview_delete_ibkr_transfer', { path: { id } })
  },
}

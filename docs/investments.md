# Investments flows — MPF, 債券, AIA

Part of the [data-flow guide](DATA_FLOW.md). Table definitions: [`mpf_accounts`, `mpf_history`, `bonds`, `bond_coupons`, `cash_accounts`, `fx_rates`, `app_meta`](database.md).

## Update MPF figures in MPF → 總覽

```text
MpfView edit form (via 編輯 in the account row's ⋯ menu)
  → PATCH /api/mpf/accounts/:id
  → backend merges the patch and validates (label required, amounts ≥ 0)
  → UPDATE one mpf_accounts row
  → if contributions or balance changed, inside the same transaction:
      → when the account has no history yet and was created before today,
        insert a synthetic baseline row at its creation date carrying the
        pre-update values (no baseline when creation is today)
      → upsert today's mpf_history row
        (ON CONFLICT account_id+recorded_on → replace)
  → GET /api/mpf reloads accounts, totals, note, and history_years
```

Editing only metadata (label, trustee, plan/contract/member numbers) writes **no** history row. Deleting a history row via MPF → 記錄 → 刪除 removes just that row; last-month and max figures recompute on the next read, since they are derived rather than stored. `synthetic` rows come from the retired workbook import, the retired month-end backfill, or the first-update baseline described above.

MPF → 記錄 lists history one year at a time:

```text
MpfHistoryView (MPF → 記錄)
  → GET /api/mpf (history_years for the year select, accounts for the labels)
  → GET /api/mpf/history?year=YYYY[&account_id=N]
      → that year's mpf_history rows (optionally one account's), newest first
  → 刪除 on a row → DELETE /api/mpf/history/:id, then the same read refetches
```

Derived on every read:

```text
per-account rate      = (balance − contributions) ÷ contributions   (empty when 0)
per-account last month = latest history row on or before last month-end
per-account max        = MAX(seed_max_*, all history rows, current),
                          rate and gain tracked independently
portfolio buy/now/%/gain = Σ contributions, Σ balance, derived
portfolio last month     = the as-of portfolio at last month-end
portfolio max            = the largest rate / largest gain independently over
                          the as-of timeline and the app_meta seeds
```

The as-of merge: for every recorded history date (plus last month-end and today), each account contributes its latest row at or before that date — an account with no eligible row falls back to its current values once it existed (`created_at` ≤ date), or is excluded before that. This carries an untouched account forward through months it was never edited and yields a true portfolio max rather than summing per-account peaks that may never have co-occurred.

The page read models on this file's views — `GET /api/mpf` (plus `GET /api/mpf/history` on 記錄), `GET /api/bonds/summary`, `GET /api/aia/summary` — are composed by `service::mpf::overview`, `service::bonds::summary`, and `service::aia::summary`; the routes only parse the query and delegate (ADR 0005).

The 備註 block saves free text via `PATCH /api/mpf/note` into `app_meta`; clearing it removes the entry.

## Load the 債券 view

```text
BondsView (債券 → 總覽)
  → GET /api/bonds/summary
      → Σ active principal, active bonds with their coupon schedules,
        matured bonds for history, and the unpaid coupons ordered by pay date
  → 收訖 on an active bond's principal → POST /api/bonds/:id/receive
      → UPDATE bonds SET received_at guarded by received_at IS NULL — 0 rows
        answers 409 before any money moves; then service::receipt stamps
        credited_account_id/credited_amount when 存入活期 is picked
      → UPDATE cash_accounts amount += credited — the chosen HKD bank
        account_id or the HKD default receipt account (不存入 sends
        bank_in: false)
      → INSERT the bond-end:<id> adjustment month_item for the maturity
        month at the credited amount — the principal when nothing was
        credited (不存入 or no default account) — (an already-stored keyed
        item is refreshed to the credited amount; skipped when the month
        has no row, where the bond-end:<id> suggestion still surfaces)
```

A bond maturing in the current month or later shows a `bond-end:<id>` suggestion (source `bond`) in its maturity month — at the principal before 收訖, at the credited amount after — until the keyed item is stored or dismissed. A bond 收訖'd before its maturity month's row exists therefore resurfaces as that suggestion once the row opens.

Coupon receipt is per-coupon (each 付息日's `received_amount`); bond 收訖 covers only the principal return. The Active/已到期 split follows 收訖 — an unreceived bond stays in Active (flagged 已到期未收 once past maturity) until its principal is confirmed.

## Add or edit a bond or coupon

```text
新增債券 / 編輯 in a bond header's ⋯ menu
  → POST /api/bonds or PATCH /api/bonds/:id
  → validate label, principal > 0, valid maturity date

新增付息 / 編輯 in a coupon row's ⋯ menu
  → POST /api/coupons or PATCH /api/coupons/:id
  → validate pay_date and non-negative amounts

刪除 → DELETE /api/bonds/:id (cascades its coupons) or /api/coupons/:id
  → permitted regardless of status; one transaction reverses each recorded
    credit on the account it went to (skipped when the account was deleted),
    retires the bond-end:<id> / coupon:<id> month items and their dismissal
    tombstones in whichever month they sit, then removes the rows
```

## Fix a coupon's rate or mark it received

```text
釐定 on a 待定 row
  → PATCH /api/coupons/:id { fixing_date, annual_rate, per_10k }
  → status becomes PENDING; the expected amount now shows

收訖 on a pending row
  → PATCH /api/coupons/:id { received_amount, account_id? }
  → status becomes RECEIVED; variance = received − expected shows
  → banks the amount into the chosen or default HKD bank account row
    (不存入 sends bank_in: false) and records the coupon:<id> adjustment
    month_item for the pay month
```

Rate fields are entered as a percent (4); the API stores the fraction. Clearing `received_amount` flips the coupon back to pending, reverses the stored bank credit, and retires the `coupon:<id>` item in whichever month it sits — plus its dismissal tombstones — so a `pay_date` moved in the same PATCH cannot orphan the old-month item. A matured bond's coupons stay editable — the receipt history remains completable after maturity.

## Load the AIA view

```text
AiaView (AIA → 總覽)
  → GET /api/aia/summary
      → every policy row with its derived balance_pct and event history,
        totals over non-excluded rows, the in-account display value, HKD
        conversions via the stored rate, the next premium-due date, and
        the section note
```

Two flags reproduce the sheet's two sums: `excluded` rows sit in the AIA account but are not the user's money (the `irene 20%` share), so they drop out of the totals; `in_account` rows feed `display_value`, the figure that should match the AIA portal — rows held in another account (`irene 年金`) count in the totals but not in `display_value`.

The 備註 block saves free text via `PATCH /api/aia/note` into `app_meta` (`aia.note`); clearing it removes the entry.

## Add or edit a policy, or update the rate

```text
新增保單 / 編輯 in a policy row's ⋯ menu
  → POST /api/aia/policies or PATCH /api/aia/policies/:id
  → validate label and non-negative USD figures
  → changing value_usd refreshes value_updated_at

編輯 on the USD → HKD card
  → PATCH /api/fx-rates/USD { rate }
  → upserts the fx_rates row — entered manually (it mirrors the
    workbook's Overview!N3 GOOGLEFINANCE cell); all HKD figures derive
    from it and are absent while unset (null clears the rate)
```

## Record a premium payment or withdrawal

```text
繳費 on a policy row
  → POST /api/aia/events { kind: "payment", event_date, amount_usd, next_pay_date }
  → one transaction: premium_usd += amount, remaining_years −= 1 (when
    set, never below zero), next_pay_date = the submitted date (the form
    proposes current +1 year); the event row snapshots the previous
    next_pay_date/remaining_years

提取 on a policy row
  → POST /api/aia/events { kind: "withdrawal", ... }
  → withdrew_usd += amount

刪除 on an event row
  → DELETE /api/aia/events/:id reverses it: the amount leaves its
    cumulative field and the snapshotted fields restore — delete is the
    undo for a misrecorded event
```

Recording a payment replaces the workbook's three manual edits (buy usd, remaining years, next pay) with one action. Amounts are entered in USD; the `irene 年金` premium paid in HKD is converted before entry.

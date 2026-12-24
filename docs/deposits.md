# 定期 flows — deposits and family deposits

Part of the [data-flow guide](DATA_FLOW.md). Table definitions: [`deposits`, `family_deposits`, `cash_accounts`, `manual_assets`, `month_items`](database.md).

## Add a deposit in 定期 → 記錄

The 新增定期 button reveals DepositForm, which collapses after a successful save.

```text
DepositForm (the 扣自 select lists the HKD bank accounts + 不扣活期,
  preselected from 銀行 — HS → the HS account, SC → 渣打, else the HKD
  default — until the user picks one)
  → POST /api/deposits
  → backend validates end_date and non-negative amounts
  → INSERT one row into deposits, sort_order appended
  → when 扣自 names an account: UPDATE cash_accounts amount -= principal
    (400 on debit_account_id unless it is an HKD bank account holding at
    least the principal) and the row stores
    debited_account_id/debited_amount; skipped for an auto-received insert
    (past end_date — a historic entry never moves today's balance)
  → INSERT the dep-start:<id> adjustment month_item of −principal for the
    start month, labeled with the deposit's label or 定期 when unlabeled
    (skipped when the deposit has no start_date or the start month has no
    row — the dep-start suggestion still surfaces then; an already-stored
    keyed item is refreshed to the new amount)
  → GET /api/deposits?year=... reloads the history list
```

The form accepts rate as a percent; the API stores the fraction. `bank` is free text with 渣打 (SC) / 恒生 (HS) presets.

A blank rate is derived on read as 利息 ÷ 本金 × 365 ÷ (end_date − start_date) calendar days, only when principal > 0, interest and start_date are present, and end_date is after start_date. The API flags such a rate `rate_derived: true`; it is never stored, so a PATCH that leaves the rate field absent keeps the column NULL rather than freezing the derived value. An entered rate always wins (`rate_derived: false`).

## Edit or delete a deposit

```text
DepositForm edit mode (via 編輯 in a DepositTable row's ⋯ menu — no 扣自
select; the placement debit is never re-synced)
  → PATCH /api/deposits/:id
  → backend merges the patch, validates, UPDATEs one row

刪除 in the row's ⋯ menu (hidden once the deposit is 收訖)
  → DELETE /api/deposits/:id
  → 404 for an unknown id; 409 for a received deposit, which changes
    nothing — its cash credit and dep-end:<id> item stay consistent
  → one transaction: UPDATE cash_accounts amount += debited_amount on the
    recorded debited_account_id (skipped when the account is gone), DELETE
    the dep-start:<id> month_item and every dep-start:<id> dismissal
    tombstone, in whichever month they sit (an edited start_date does not
    move the stored item), then DELETE the deposits row
```

Derived fields (`total`, `status`, end month/year) change automatically on the next read.

A 未到期定期 row's ⋯ menu also lists 加到日曆 before 編輯: it opens Google Calendar's new-event editor in a new tab, pre-filled as an all-day event on the 到期日 with the row's figures in the details — no API call, nothing stored. History rows don't offer it. The link pre-selects the Private calendar named by the `calendar_private_id` setting (edited in 設定 → 日曆); while it's empty the event opens on the default calendar.

## Load the 定期 views

```text
DepositsView (定期 → 總覽)
  → GET /api/deposits/summary
      → upcoming list (unreceived deposits, earliest end first — an
        end_date in the past without 收訖 shows 已到期未收)
      → active totals, month buckets, bank rollups with each bank's
        principal share (all receipt-based — the same unreceived
        deposits the list shows)
      → year tables for every end year present, plus the current year
  → 收訖 on an upcoming row → POST /api/deposits/:id/receive
      → UPDATE deposits SET received_at (+ interest correction) guarded by
        received_at IS NULL — 0 rows answers 409 before any money moves;
        then service::receipt stamps credited_account_id/credited_amount
        when 存入活期 is picked; a 收訖日 earlier than the stored end_date — 提早贖回 — also
        shortens end_date to the 收訖日 and appends
        `提早贖回，原到期 <original end_date>` to note1 (the annotation
        alone when note1 was empty); a 收訖日 at or after end_date leaves
        end_date and note1 unchanged
      → UPDATE cash_accounts amount += principal + (corrected) interest —
        the chosen HKD bank account_id or the HKD default receipt account
        (不存入 sends bank_in: false); the amount is fixed, not user-entered
      → INSERT the dep-end:<id> adjustment month_item for the end month
        for the same amount — the received month on 提早贖回, so an early
        收訖 never writes to the contract end month (an already-stored
        keyed item is refreshed to the receipt amount; skipped when the
        month has no row)

DepositHistoryView (定期 → 記錄)
  → GET /api/deposits/summary
      → history_years for the year selector
  → GET /api/deposits?year=YYYY&order=desc
      → history rows for the selected year
  → 收訖 on an unreceived row runs the same POST /api/deposits/:id/receive
    flow, via the shared DepositReceiveForm both views use
```

The list and every total/rollup are receipt-based: a deposit counts while it is not 收訖, whatever its `end_date`, and leaves on 收訖 (a stored `received_at`) — including a deposit 收訖'd early. An overdue-but-unreceived deposit shows 已到期未收 in the list and still counts in active principal, 已定期, and live 流動資產 until the user runs 收訖 → 存入活期, which moves the money into a cash_accounts row.

The summary endpoints are composed by `service::deposits::summary` and `service::family::summary` — the routes only parse the query and delegate (ADR 0005).

The 手動步驟提醒 checklists (定期 start step / 定期 end step) are static hints for the `Month Stat`, `回報率`, `Overview`, and money-master bookkeeping that used to live in the workbook.

## Load the 家人 → 定期 view

```text
FamilyDepositsView (家人 → 定期)
  → GET /api/family/deposits/summary
      → one section per holder (anyone with deposits or a stored note):
        their note, the unreceived 未到期 list ordered by end date
        (flagging 已到期未收 where past due), 活躍本金 = Σ principal over
        the holder's unreceived deposits (a matured one keeps counting
        until 收訖)
      → history_years for the year selector
  → GET /api/family/deposits?year=YYYY&order=desc
      → 記錄 rows for the selected year
  → holder chips (全部 + one per holder) filter the sections
```

```text
新增定期 / 編輯 in a row's ⋯ menu
  → POST /api/family/deposits or PATCH /api/family/deposits/:id
  → validates holder (required, trimmed), end_date, non-negative amounts —
    the same rules as 定期 minus the rate (there is no rate field; the
    bank's stepped-rate schedule goes in note)

收訖 on an upcoming row
  → POST /api/family/deposits/:id/receive { received_at?, interest? }
  → marks the deposit received (409 if already received) and optionally
    corrects the interest actually paid — nothing else happens: no cash
    manual_assets credit, no month item, no suggestion, and a past
    end_date is never auto-received on create/edit. The same 提早贖回
    rule as 定期 applies: a 收訖日 earlier than end_date shortens
    end_date to the 收訖日 and appends `提早贖回，原到期 <original
    end_date>` to note

刪除 → DELETE /api/family/deposits/:id
```

The 未到期定期 rows' ⋯ menu has the same 加到日曆 action — a pre-filled Google Calendar all-day event on the 到期日 in a new tab, with a 持有人 line added to the details; the 定期記錄 rows don't offer it. Holder `Irene`'s events open on the default calendar; every other holder pre-selects the Private calendar from `calendar_private_id` (設定 → 日曆), falling back to the default calendar while it's empty.

```text
編輯 on a holder's note block
  → PUT /api/family/holders/:holder/note { note }
  → writes the family.note.<holder> app_meta key; empty/null deletes it
  → the note survives deleting the holder's last deposit
```

Isolation: `family_deposits` rows are records only — they never enter 定期!B1, Overview 已定期/半流動資金/總數/流動資產, Month Stat 利息/`interest_auto`/suggestions, or the 回顧 figures.

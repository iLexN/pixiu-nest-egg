# Design

## Interface

```rust
// backend/src/service/months/candidates.rs
pub(crate) async fn record(
    conn: &mut sqlx::SqliteConnection,
    key: &CandidateKey,
) -> Result<(), StoreError>;

pub(crate) async fn unrecord(
    conn: &mut sqlx::SqliteConnection,
    key: &CandidateKey,
    now: &str,
) -> Result<(), StoreError>;
```

Registered `pub(crate) mod candidates` alongside `book`/`read`/`write`
inside `service::months`.

## `record` dispatch

| Key | Store event loader | `calc` builder |
|---|---|---|
| `DepStart(id)` | `deposits::suggestion_event` | `dep_start` |
| `DepEnd(id)` | `deposits::suggestion_event` | `dep_end` |
| `BondEnd(id)` | `bonds::bond_end_event` | `bond_end` |
| `Coupon(id)` | `bonds::coupon_event` | `coupon` |
| `Div(id)` | `dividends::suggestion_receipt` | `dividend` |
| `Ibkr(id)` | `ibkr::transfer_event` | `ibkr` |

`Option<event>` chains to `Option<Candidate>` via `and_then`; `Some` →
`months::record_candidate`. `Trade`/`AiaPay`/`PoolInput` → `unreachable!`
(never service-written).

## `unrecord` dispatch

| Key | Money ref | Verb |
|---|---|---|
| `DepStart(id)` | `deposits::load_debit` | `cash_movement::refund` |
| `DepEnd(_)` | — | retire only (received deposits can't be deleted) |
| `BondEnd(id)` | `bonds::bond_credit` | `cash_movement::reverse` |
| `Coupon(id)` | `bonds::coupon_credit` | `cash_movement::reverse` |
| `Div(id)` | `dividends::credit` | `cash_movement::reverse` |
| `Ibkr(id)` | `ibkr::load_transfer` | `shift` on both legs (+to from_account, −to broker) |
| `Trade`/`AiaPay`/`PoolInput` | — | `unreachable!` |

Every arm ends with `months::retire_candidate(conn, key)`.

## Call-site rewrites

- `deposits::place` — drop `suggestion_event`/`dep_start`/`record_candidate`
  → `candidates::record(conn, &CandidateKey::DepStart(id))`.
- `deposits::receive` — → `record(&CandidateKey::DepEnd(id))`.
- `deposits::delete` — `load_debit`+`refund`+`retire_candidate` →
  `unrecord(&CandidateKey::DepStart(id), &now)`.
- `bonds::receive` — → `record(&CandidateKey::BondEnd(id))`.
- `bonds::update_coupon` — receive arm → `record(&Coupon(id))`; clear arm
  keeps `set_coupon_credit(None)` locally → `unrecord(&Coupon(id), &now)`.
- `bonds::delete_coupon` — → `unrecord(&Coupon(id), &now)`.
- `bonds::delete` — `unrecord(&BondEnd(id))` + loop `unrecord(&Coupon(cid))`
  over `coupon_ids_for_bond` (new store fn, replacing
  `coupon_credits_for_bond` here if nothing else uses it).
- `dividends::update` — receive arm → `record(&Div(id))`; clear arm keeps
  `set_credit(None)` → `unrecord(&Div(id), &now)`.
- `dividends::delete` — → `unrecord(&Div(id), &now)`.
- `ibkr::create` — → `record(&Ibkr(id))`.
- `ibkr::delete_transfer` — `unrecord(&Ibkr(id), &now)` (the shift-pair
  moves inside the arm; the outer `load_transfer` stays for the response).

## Stays local

Transaction skeletons, already-received guards, `mark_received`/
`set_credit`/`set_coupon_credit` stamps (they take the `Credit` returned
by `cash_movement::credit`, which the sites still call), and
`credit`-amount derivation (deposit principal+interest vs
`input.credit_amount` vs user-entered).

## Verification

`cargo test`, `cargo clippy --all-targets -- -D warnings`,
`cargo fmt --check`. The existing inline tests exercise every arm through
the service calls — no new test surface needed; if `coupon_credits_for_bond`
loses its only caller, remove it with the lookup swap.

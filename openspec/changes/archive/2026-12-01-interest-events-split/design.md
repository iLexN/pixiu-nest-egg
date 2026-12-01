# Design

The split follows consumer need, not field kind. Three read-shapes exist
today, and each gets a type that states it:

## `InterestEvents` — the receipt trio

```rust
/// The dated receipts the 利息 math reads: every deposit (interest by
/// `end_date`), the HK dividends, and the bond coupons.
#[derive(Debug, Default)]
pub struct InterestEvents {
    pub deposits: Vec<SuggestionDeposit>,
    pub dividends: Vec<SuggestionReceipt>,
    pub coupons: Vec<SuggestionReceipt>,
}
```

Defined in `calc/suggestions.rs` directly above `SuggestionEvents`, exported
through the existing `pub use suggestions::*`. Named after its consumers:
`interest_components`, `auto_interest`, `load_interest_events`.

Consumers re-typed, signatures otherwise unchanged:

- `interest_components(month, &InterestEvents)`, `auto_interest(month,
  &InterestEvents)` — the three loops read `events.deposits` etc. as before.
- `ForecastInput.events: &'a InterestEvents` — forecast reads only
  `dividends`/`coupons` from it (deposits arrive via `input.deposits`), so
  the field narrows to exactly what it uses.
- `service::months::book::load_interest_events` returns `InterestEvents` —
  the mostly-empty-struct construction disappears entirely.
- `MonthBook::assemble`, `stat_rows_no_live`, `to_stat_rows`, and
  `service::forecast::build_with_ctx` pass it through; `to_stat_rows`'s
  `auto_interest(month, events)` call is unchanged in shape.

## `SuggestionEvents` — receipts plus suggestion-only fields

```rust
#[derive(Debug, Default)]
pub struct SuggestionEvents {
    /// The receipt trio — `interest` so the suggestion builder can hand the
    /// same events to `interest_components`.
    pub interest: InterestEvents,
    pub trades: Vec<SuggestionTrade>,
    pub bonds: Vec<SuggestionBond>,
    pub aia_payments: Vec<SuggestionAiaPayment>,
    pub ibkr_transfers: Vec<SuggestionIbkrTransfer>,
    pub pool_input: f64,
    pub usd_hkd_rate: Option<f64>,
}
```

- `build_suggestions` reads `events.interest.deposits`, `events.trades`,
  etc. — its loops are unchanged in logic.
- `load_events` builds `InterestEvents` once (the same three range-scoped
  loads) and nests it — same queries, same order.
- `months/read.rs` calls `interest_components(&month_key, &events.interest)`
  alongside `build_suggestions(&month_key, &events, ...)`.
- `pool_input`/`usd_hkd_rate` stay flat — only `build_suggestions` reads
  them; a third struct would split one consumer's inputs for nothing.

Embedding (rather than passing `&InterestEvents` plus a second bag to
`build_suggestions`) keeps the single-struct signature and gives the
interest path a named namespace.

## Preserved semantics

Same queries, same ordering, same candidate keys, same interest figures;
all ~40 `SuggestionEvents::default()`/literal sites in `calc/forecast.rs`
and the `suggestions.rs` test fixture are mechanical re-typings.

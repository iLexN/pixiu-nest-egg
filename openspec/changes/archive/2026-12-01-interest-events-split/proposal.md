# Split the receipt trio out of SuggestionEvents

## Why

`calc::SuggestionEvents` is a nine-field grab-bag whose producers each fill
a different subset:

- `load_interest_events` fills only `deposits`/`dividends`/`coupons` and
  zeroes the other six fields — its own doc apologizes ("other fields stay
  empty — `interest_components` reads only these three").
- `load_events` fills all nine for `build_suggestions`.
- `ForecastInput.events` borrows the whole struct but reads only
  `dividends`/`coupons` (deposits already arrive via `input.deposits`).

The type therefore claims a need no consumer has: `interest_components` and
`auto_interest` take `&SuggestionEvents` but read three fields, so a caller
must know — by convention alone — which fields are meaningful. The
"empty-fields" struct is a latent trap: a future reader could populate (or
read) a field that silently never matters.

## What changes

- New `calc::InterestEvents { deposits, dividends, coupons }` — the receipt
  trio the interest math consumes.
- `load_interest_events` returns `InterestEvents` (the name finally tells
  the truth); `interest_components`/`auto_interest`/`ForecastInput.events`
  re-type to it.
- `SuggestionEvents` keeps the suggestion-only fields (`trades`, `bonds`,
  `aia_payments`, `ibkr_transfers`, `pool_input`, `usd_hkd_rate`) and embeds
  the trio as `pub interest: InterestEvents`; `load_events` builds the trio
  once inside it.
- `months/read.rs` passes `&events.interest` to `interest_components`.

## Out of scope

- No query changes, no load reordering, no response changes — pure refactor,
  `skip_specs: true`.
- The deferred one-liners (`pay_date` Corrupt-vs-Validation,
  `months::write::upsert`'s `live_totals` wrap) stay separate.

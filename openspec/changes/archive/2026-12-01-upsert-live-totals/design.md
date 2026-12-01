# Design

`wealth::live_totals` is `totals_input` + `calc::live_totals` — identical
output, identical queries, identical `StoreError` propagation. The create
arm swaps to it verbatim.

The recapture arm (`patch.recapture == Some(true)`) keeps `totals_input`
because it consumes `input.cash_sum` for the 月初 re-snapshot in addition
to the derived totals — `live_totals` discards the input it needs.

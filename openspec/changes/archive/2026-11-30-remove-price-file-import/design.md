# Design

## Context

See proposal.md — Why. The pieces that constrain the approach:

- `backend/src/prices.rs` holds both the file path (`parse` → `PriceUpload` → `apply`) and the fetch path (`fetch_market` → `fetch_market_inner` → `apply`). `apply` is shared: resolve symbols → one transaction of `set_price` + `price_updated_at` → `record_market` per touched market → `PriceReport`. It is the crate-root module the layer rules allow to return `ApiError` outside `routes/` — that stays true after this change since `apply`/`fetch_market` keep `ApiError` signatures.
- Three entry points call into the file path: the `upload_prices` route, the `import_prices` bin, and the SummaryView file picker.
- `PriceReport`, `PriceUpdate`, `InvalidPriceEntry`, `RawPriceEntry`, `fmtPriceReport`, and the `manual_price`/`price_updated_at` columns are shared with the fetch path and stay untouched.

## Goals / Non-Goals

**Goals:**
- Remove the file-import surface completely — button, endpoint, CLI, parse path, input file — in one change.
- Leave `prices.rs` shaped as if the file format never existed: `apply` takes resolved entries, fetch is the only producer.
- Keep `market_history` recording identical for the fetch path.

**Non-Goals:**
- Changing fetch behavior, `PriceReport` shape, or stored price columns.
- Any fallback bulk-import path — explicitly rejected (see Decisions).

## Decisions

- **All three entry points go in one change.** The endpoint exists only to serve the button; the CLI exists only to serve the file. Splitting the removal would leave dead API surface or dead code in-tree. The archived `2026-09-15-add-price-upload` change plus git history preserve the feature if it is ever wanted back.
- **No bulk fallback kept.** Per-stock manual 現價 edit covers the "Yahoo is down / wrong price" case. Alternative considered — keep the CLI as an emergency path — rejected: an untested offline path kept "just in case" is exactly the rot this change removes, and re-adding it from history is cheap.
- **Drop `parse` and `PriceUpload`; `apply` becomes a private `&[RawPriceEntry] -> ApplyOutcome`.** `PriceUpload` exists only as the `{"stocks": [...]}` deserialization target; `fetch_market_inner` already builds `RawPriceEntry` values itself, so after the removal the wrapper has no producer. Alternative — keep the signature for a smaller diff — rejected: dead code by definition. The `parse`-based tests are reworked to build entries inline. Post-implementation simplification (review findings): `RawPriceEntry` drops its file-format `Option` fields and dead `Deserialize`/`ToSchema` derives, `apply` drops to private and returns an internal `ApplyOutcome` instead of a `PriceReport` whose `failed`/`fx` the only caller always overwrote; the API-visible `PriceReport` is composed in `fetch_market_inner` unchanged.
- **Keep `apply`'s per-market `record_market` loop.** After this change only a market-scoped fetch calls `apply`, so at most one market can have resolved entries — the two-market loop becomes defensive. It stays: the loop is correct, already tested, and spec'd ("each touched market has a history row"), and removing it saves nothing while weakening the guarantee.
- **Spec: delete the three file-import requirements outright rather than folding them into fetch.** Symbol resolution and upload-report semantics survive only as fetch internals, already covered by the "Yahoo Finance price fetch" and "Price-fetch report" requirements; restating them for fetch would duplicate scenarios.
- **Reword, don't drop, the both-markets history scenario.** No remaining entry point touches both markets in one call, but `apply` still records every touched market — the scenario is reworded to "a bulk price update applies new 現價 values" / "each touched market has a history row", preserving the assertion that recording happens inside the write path, not lazily on a later summary view.
- **Repo-root `current-price.json` is deleted.** It is input for a feature that no longer exists; keeping it implies the import path still works.
- **Glossary fix rides along.** `GLOSSARY.md`'s 現價 entry still says "no market-data feed exists" — stale since `2026-11-26-fetch-live-prices`; this change updates it to name manual entry and user-triggered fetch as the origins.

## Risks / Trade-offs

- [Someone still generates `current-price.json` out of habit] → The file is deleted and both entry points are gone, so the mistake surfaces immediately; prices go in via 更新現價 or manual edit.
- [A symbol Yahoo can't price becomes unupdatable in bulk] → Accepted: per-stock manual edit covers it; this was the explicit trade-off for deleting the fallback.
- [A future want for bulk import] → Recoverable from git history and the archived `2026-09-15-add-price-upload` change; the `apply`/`resolve` core still exists for the fetch path.

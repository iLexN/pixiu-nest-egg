# Horizontal backend layers and the two-tier write seam

The backend is horizontally layered — `routes/` (thin HTTP adapters, no SQL) → `service/` (multi-store and domain-rule composition) → `store/` (all SQL, returns `StoreError`), with `calc/` pure (no sqlx/axum) — chosen over vertical feature slices so each layer has a grep-checkable rule. Writes use a **two-tier seam**: single-domain atomic operations (cascades, batch writes) live in `store/` as pool-taking entry points next to `*_tx` variants; multi-store workflows and domain rules (merge precedence, dismissal clearing, apply/undo, history-on-change) live in `service/` behind `ServiceError`. Routes never call `pool.begin()`. Domain validation travels with the workflow; shape validation (parse, ranges, "at least one field") stays in routes.

### Considered options
- "Everything through service" — rejected: a `service::bonds::remove` that only calls the store is a shallow pass-through, the exact thing the refactor existed to remove.
- Repository traits / DI / ports-adapters — rejected: non-goals; tests use `db::connect_memory()`.
- Vertical feature slices — rejected: rules can't be grep-enforced across slices.

Source: `openspec/changes/archive/2026-10-08-layered-backend-architecture`, `2026-11-05-service-seam-writes`.

### Amendment (2026-11-16)

Page read models (`GET …/summary`) live in `service/`; routes only parse the query and call it. The read model's types split three ways: the envelope (and components `service/` builds literally) lives next to its builder, `calc`-produced projections live next to their producer in `calc/`, and stored rows/patch bodies/domain enums stay in `models/`.

### Amendment (2026-11-18)

Stored `YYYY-MM-DD` columns parse through `store::stored_date` — a failed parse is `Corrupt` (409), never a request error. Two explicitly different rules, not drift: request-input dates validate to `FieldError` (routes/`service`), and deliberate leniency (`.ok()`/`.unwrap_or` defaults on optional stored values) stays lenient.

### Amendment (2026-12-28)

Single-domain list reads (`GET /api/…` list endpoints — stocks, trades, deposits,
bonds, dividends, family, aia, cash-accounts, manual-assets, fx, ibkr transfers)
call `store/` directly from `routes/`: a forwarding `service::<domain>::list` would
be the shallow pass-through rejected above under "Everything through service".
Reads that assemble multiple stores or derive figures (the `…/summary` page read
models, and `months::list` through `MonthBook`) go through `service/`. The read
convention is therefore: single-domain list → `store`, assembled/derived read →
`service`.

# PATCH-merge vocabulary lives in patch.rs; no generic update

Architecture-review candidate (2026-12-02): the ~8 service `update`
functions share a body-plan — load the row → `merge_text`/`merge_num` per
field → validate → write → reload — and a generic `update_with<Row, Patch>`
was proposed to deepen it.

**Decision: the idiom is already as deep as it gets.** `patch.rs` owns the
reusable vocabulary (`merge`, `merge_opt`, `merge_num`, `merge_text`, ~80
call sites). What remains in each `update` is domain content, not shared
shape: which fields merge how, which input struct validates, which side
effects fire (dividends' gross↔net resolution and 收訖 transition, trades'
market guard and settlement re-derivation, stocks' code-uniqueness check
and price-timestamp semantics). A generic update would need per-domain
plugs for all of that — an interface at least as complex as the frame it
replaces.

Do not re-propose a shared `update_with` abstraction in future reviews. If
a domain's `update` deviates from the read-identically frame, fix it
per-domain (e.g. `stocks::update` lacks a `ValidatedStock` input and calls
`update_stock` with 12 positional args — worth a `ValidatedStock`-style
input when stocks is next touched), not by adding a cross-domain seam.

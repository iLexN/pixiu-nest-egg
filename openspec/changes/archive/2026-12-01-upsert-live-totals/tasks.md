# Tasks

## 1. Collapse the create arm

- [x] 1.1 `service/months/write.rs:29`: `let live = crate::service::wealth::live_totals(pool).await?;`. The recapture arm is untouched (needs `cash_sum`). Verify: `cargo test months` green, `cargo clippy --all-targets -- -D warnings` clean.

## 2. Verify + restart

- [x] 2.1 `cargo test`, `cargo fmt --check` green; restart the backend per AGENTS and confirm `GET /api/months` answers on the live DB.

## Workflow follow-up

- Archive the change after verification (`openspec archive`; `skip_specs: true` — no delta sync).

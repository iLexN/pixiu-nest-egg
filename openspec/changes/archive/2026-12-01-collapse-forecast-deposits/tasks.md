# Tasks

## 1. Collapse the field

- [x] 1.1 `backend/src/calc/forecast.rs`: delete `ForecastInput.deposits`,
  move its doc onto `events`; `input.deposits` → `input.events.deposits`
  at the finishing and starting filters. Verify: `cargo build` shows
  every stale reference.
- [x] 1.2 `backend/src/service/forecast.rs`: drop
  `deposits: &events.deposits` from the `ForecastInput` literal. Verify:
  `cargo build` clean.

## 2. Tests

- [x] 2.1 `forecast_input`/`grid_for` drop the `deposits` param; fold the
  deposit vecs into the `InterestEvents` literals at the sites that
  passed one. Verify: `cargo test calc::forecast` green with equivalent
  assertions.

## 3. Verify + restart

- [x] 3.1 `cargo test`, `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check` — all green; `pnpm` untouched (no frontend
  changes). Restart the backend per AGENTS and confirm
  `GET /api/forecast` answers on the live DB.

## Workflow follow-up

- Archive the change after verification (`openspec archive`;
  `skip_specs: true` — no delta sync).

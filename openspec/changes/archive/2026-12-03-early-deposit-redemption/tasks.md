# Tasks

## 1. Deposit 收訖 shortens end_date

- [x] 1.1 In `service/deposits.rs::receive`, compute `new_end = min(deposit.end_date, input.received_at)`; when shortened, build `note1` = existing content + `提早贖回，原到期 <old end_date>` (annotation alone when `note1` is empty); pass both to `store::deposits::mark_received`. Verify: inline test — early 收訖 stores the shortened `end_date`, appends the annotation, and the `dep-end` item lands in the received month.
- [x] 1.2 Extend `store/deposits.rs::mark_received`'s UPDATE with `end_date` and `note1` params. Verify: inline test — on-time/late 收訖 leaves `end_date` and `note1` untouched and the `dep-end` item stays in the end month.
- [x] 1.3 Update `docs/deposits.md` receive flow to state the early-redemption shortening + note annotation. Verify: doc matches the spec delta's scenario text.

## 2. Family deposit parity

- [x] 2.1 Apply the same `min(end_date, received_at)` + `提早贖回，原到期 <old end_date>` annotation (into `note`) in `service/family.rs::mark_received` and `store/family.rs::mark_received`. Verify: inline test — early family 收訖 shortens `end_date` and annotates `note`; on-time leaves both unchanged.

## 3. Receive-dialog hints

- [x] 3.1 `frontend/src/components/DepositReceiveForm.vue`: muted `提早贖回：到期日將改為收訖日` line shown while `received_at < deposit.end_date`. Verify: `pnpm exec vue-tsc --noEmit` clean; manual check on a scratch deposit.
- [x] 3.2 `frontend/src/views/FamilyDepositsView.vue` 收訖 dialog: same hint while `receiving.received_at < receiving.deposit.end_date`. Verify: `pnpm exec vue-tsc --noEmit` clean.

## 4. Glossary and verification

- [x] 4.1 Add **提早贖回** to `GLOSSARY.md` (early 收訖 that shortens `end_date` and annotates the original maturity in note1/note). Verify: term entry follows the glossary format.
- [x] 4.2 Run `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, and `cd frontend && pnpm build`. Verify: all pass.
- [x] 4.3 Restart the backend (`lsof -ti :8787 | xargs kill`; detached `nohup cargo run -p wealth-backend --bin wealth-backend > /tmp/wealth-backend.log 2>&1 < /dev/null & disown`) and confirm the API answers. Verify: `curl` a read endpoint returns 200.

## Workflow follow-up

- Optionally hand-annotate SC-7573's `note1` with `提早贖回，原到期 <original date>` once the user confirms the date (the note's schedule ends 01 Mar 2027).
- Archive the change after review, syncing delta specs into `openspec/specs/`.

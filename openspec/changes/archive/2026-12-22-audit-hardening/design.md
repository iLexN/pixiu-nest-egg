# Design

## Atomic receive guard: guard inside the write, not a re-read

The receive paths already run credit + mark + month-item in one transaction. The hole is that the already-received decision is made from a row loaded *before* the transaction. Two shapes were considered:

- **Re-read the row inside the transaction** — rejected: correctness then depends on SQLite journal-mode locking subtleties (in rollback-journal mode a concurrent writer cannot commit while a reader holds SHARED, so some interleavings serialize and some deadlock into `SQLITE_BUSY`; under WAL the snapshot rules differ again). Behavior should not rest on accident of locking internals.
- **Make the write itself the check (chosen)** — the UPDATE carries the guard in its WHERE clause and returns `rows_affected`; zero rows means another receive won the race, the service returns `Err(Conflict)`, and the transaction rollback undoes the credit automatically because everything is one transaction. Correct regardless of journal mode.

Two guard flavors, matching the two endpoint shapes:

- Bond/deposit dedicated receive endpoints: receipt is irreversible, so the guard is `AND received_at IS NULL` on `mark_received`.
- Coupon/dividend PATCH transitions: a plain edit of an unreceived row must still pass, so the guard is optimistic concurrency on the value the decision was based on — `AND received_amount IS ?` bound to the pre-transaction value. SQLite `IS` is NULL-safe equality, so one predicate covers both the NULL and non-NULL cases. Zero rows affected → `Err(Conflict)`.

The pre-transaction guards stay as cheap fast paths; they are no longer load-bearing.

## Sign validation placement

Receive-input validation lives in the route layer with the existing `finite_or` finiteness check, matching how coupon/dividend input validation already rejects negatives. Zero stays accepted everywhere: a zero credit is the user recording that nothing came back, and a zero 現價 follows the spec'd exclusion-from-totals path.

## Settings and fx atomicity

`fx::set` already takes a generic `sqlx::Executor`, so the US price refresh just moves the write inside the existing price transaction. `set_pool_rate` takes the pool directly; it gains the same executor-generic shape so the settings PATCH can wrap it and `SettingsPatch::apply` in one transaction, mirroring `update_ibkr`.

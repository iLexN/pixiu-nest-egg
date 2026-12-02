-- no-transaction
-- Widen the cash_accounts role CHECK to 'bank','broker','card' — same
-- table-rebuild shape as 0029's manual_assets rebuild, but cash_accounts is
-- the FK parent of deposits/bond_coupons/dividends/ibkr_transfers rows with
-- ON DELETE SET NULL, and connections run with foreign_keys=ON: a DROP TABLE
-- inside the per-migration transaction would fire implicit deletes and null
-- every one of those references. This script therefore opts out of the sqlx
-- transaction and wraps the rebuild in its own, with foreign_keys OFF around
-- it (the pragma is a no-op inside a transaction, so it must be toggled
-- outside BEGIN/COMMIT).

PRAGMA foreign_keys = OFF;
BEGIN;

CREATE TABLE cash_accounts_new (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    label              TEXT    NOT NULL UNIQUE,
    currency           TEXT    NOT NULL CHECK (currency IN ('HKD','USD')),
    role               TEXT    NOT NULL CHECK (role IN ('bank','broker','card')),
    amount             REAL    NOT NULL DEFAULT 0,
    is_default_receipt INTEGER NOT NULL DEFAULT 0 CHECK (is_default_receipt IN (0,1)),
    sort_order         INTEGER NOT NULL,
    updated_at         TEXT    NOT NULL,
    CHECK (role = 'broker' OR currency = 'HKD')
);

INSERT INTO cash_accounts_new (id, label, currency, role, amount, is_default_receipt, sort_order, updated_at)
SELECT id, label, currency, role, amount, is_default_receipt, sort_order, updated_at
FROM cash_accounts;

-- The AUTOINCREMENT high-water mark must not go backwards: deleted rows may
-- have pushed the old table's seq past max(id). Carry it over while it is
-- ahead; the RENAME below renames the row to 'cash_accounts' again.
INSERT INTO sqlite_sequence (name, seq)
SELECT 'cash_accounts_new', seq FROM sqlite_sequence
WHERE name = 'cash_accounts'
  AND NOT EXISTS (SELECT 1 FROM sqlite_sequence WHERE name = 'cash_accounts_new');
UPDATE sqlite_sequence
SET seq = MAX(
    seq,
    COALESCE((SELECT seq FROM sqlite_sequence WHERE name = 'cash_accounts'), seq)
)
WHERE name = 'cash_accounts_new';

DROP TABLE cash_accounts;
ALTER TABLE cash_accounts_new RENAME TO cash_accounts;

CREATE UNIQUE INDEX idx_cash_accounts_default ON cash_accounts (currency) WHERE is_default_receipt = 1;
CREATE UNIQUE INDEX idx_cash_accounts_broker  ON cash_accounts (currency) WHERE role = 'broker';

COMMIT;
PRAGMA foreign_keys = ON;

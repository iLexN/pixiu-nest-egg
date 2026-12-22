//! The write-side registry for month-item candidates: which store event
//! feeds which `calc` candidate builder, and which stored money ref feeds
//! which reversal verb, keyed by `CandidateKey`. The write path's twin of
//! `book::load_events` — the read path that centralizes the same mapping
//! for suggestions. The 收訖 credit → stamp → record sequence and its
//! reverse live in `service::receipt`; domain services keep only their
//! load → guard → guarded write skeleton.

use crate::calc::{CandidateKey, bond_end, coupon, dep_end, dep_start, dividend, ibkr};
use crate::service::cash_movement;
use crate::store::{StoreError, bonds, deposits, dividends, ibkr as ibkr_store, months};

/// The candidate keys the service write path can record or reverse.
/// `Trade`, `AiaPay` and `PoolInput` are suggestion-read only — they never
/// carry a service-written credit — so they are unrepresentable here and the
/// registry cannot be called with them.
#[derive(Debug, Clone, Copy)]
pub(crate) enum WriteCandidateKey {
    DepStart(i64),
    DepEnd(i64),
    BondEnd(i64),
    Coupon(i64),
    Div(i64),
    Ibkr(i64),
}

impl WriteCandidateKey {
    /// The wide key the read/suggestion side and the stored `auto_key` use.
    fn key(self) -> CandidateKey {
        match self {
            WriteCandidateKey::DepStart(id) => CandidateKey::DepStart(id),
            WriteCandidateKey::DepEnd(id) => CandidateKey::DepEnd(id),
            WriteCandidateKey::BondEnd(id) => CandidateKey::BondEnd(id),
            WriteCandidateKey::Coupon(id) => CandidateKey::Coupon(id),
            WriteCandidateKey::Div(id) => CandidateKey::Div(id),
            WriteCandidateKey::Ibkr(id) => CandidateKey::Ibkr(id),
        }
    }
}

/// Rebuild the stored-row event for `key`, build its candidate the same
/// way the suggestion read did, and record it as the month's item —
/// clearing any dismissal for the key. A `None` event or `None` candidate
/// records nothing.
pub(crate) async fn record(
    conn: &mut sqlx::SqliteConnection,
    key: WriteCandidateKey,
) -> Result<(), StoreError> {
    let candidate = match key {
        WriteCandidateKey::DepStart(id) => deposits::suggestion_event(&mut *conn, id)
            .await?
            .as_ref()
            .and_then(dep_start),
        WriteCandidateKey::DepEnd(id) => deposits::suggestion_event(&mut *conn, id)
            .await?
            .as_ref()
            .and_then(dep_end),
        WriteCandidateKey::BondEnd(id) => bonds::bond_end_event(&mut *conn, id)
            .await?
            .as_ref()
            .and_then(bond_end),
        WriteCandidateKey::Coupon(id) => bonds::coupon_event(&mut *conn, id)
            .await?
            .as_ref()
            .and_then(coupon),
        WriteCandidateKey::Div(id) => dividends::suggestion_receipt(&mut *conn, id)
            .await?
            .as_ref()
            .and_then(dividend),
        WriteCandidateKey::Ibkr(id) => ibkr_store::transfer_event(&mut *conn, id)
            .await?
            .as_ref()
            .and_then(ibkr),
    };
    if let Some(candidate) = candidate {
        months::record_candidate(conn, &candidate).await?;
    }
    Ok(())
}

/// Undo the money move recorded for `key` — the stored credit/debit
/// reversal (`reverse`/`refund`) or a 轉入's shift pair — then retire the
/// month item and its dismissal tombstones in whichever month they sit.
/// A `DepEnd` reverses the stored 收訖 credit like `BondEnd` — no endpoint
/// un-receives a deposit (ADR-0008), but `receipt::clear` stays correct for
/// every key.
pub(crate) async fn unrecord(
    conn: &mut sqlx::SqliteConnection,
    key: WriteCandidateKey,
    now: &str,
) -> Result<(), StoreError> {
    match key {
        WriteCandidateKey::DepStart(id) => {
            let debit = deposits::load_debit(&mut *conn, id).await?;
            cash_movement::refund(conn, debit, now).await?;
        }
        WriteCandidateKey::DepEnd(id) => {
            let credit = deposits::credit(&mut *conn, id).await?;
            cash_movement::reverse(conn, credit, now).await?;
        }
        WriteCandidateKey::BondEnd(id) => {
            let credit = bonds::bond_credit(&mut *conn, id).await?;
            cash_movement::reverse(conn, credit, now).await?;
        }
        WriteCandidateKey::Coupon(id) => {
            let credit = bonds::coupon_credit(&mut *conn, id).await?;
            cash_movement::reverse(conn, credit, now).await?;
        }
        WriteCandidateKey::Div(id) => {
            let credit = dividends::credit(&mut *conn, id).await?;
            cash_movement::reverse(conn, credit, now).await?;
        }
        WriteCandidateKey::Ibkr(id) => {
            let transfer = ibkr_store::load_transfer(&mut *conn, id).await?;
            cash_movement::shift(
                &mut *conn,
                transfer.from_account_id,
                transfer.amount_hkd,
                now,
            )
            .await?;
            cash_movement::shift(conn, transfer.broker_account_id, -transfer.amount_hkd, now)
                .await?;
        }
    }
    months::retire_candidate(conn, &key.key()).await
}

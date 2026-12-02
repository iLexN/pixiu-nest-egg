//! The write-side registry for month-item candidates: which store event
//! feeds which `calc` candidate builder, and which stored money ref feeds
//! which reversal verb, keyed by `CandidateKey`. The write path's twin of
//! `book::load_events` — the read path that centralizes the same mapping
//! for suggestions. Per-domain transaction skeletons (load → guard →
//! credit → stamp → commit) stay in the domain services.

use crate::calc::{CandidateKey, bond_end, coupon, dep_end, dep_start, dividend, ibkr};
use crate::service::cash_movement;
use crate::store::{StoreError, bonds, deposits, dividends, ibkr as ibkr_store, months};

/// Rebuild the stored-row event for `key`, build its candidate the same
/// way the suggestion read did, and record it as the month's item —
/// clearing any dismissal for the key. A `None` event or `None` candidate
/// records nothing.
pub(crate) async fn record(
    conn: &mut sqlx::SqliteConnection,
    key: &CandidateKey,
) -> Result<(), StoreError> {
    let candidate = match *key {
        CandidateKey::DepStart(id) => deposits::suggestion_event(&mut *conn, id)
            .await?
            .as_ref()
            .and_then(dep_start),
        CandidateKey::DepEnd(id) => deposits::suggestion_event(&mut *conn, id)
            .await?
            .as_ref()
            .and_then(dep_end),
        CandidateKey::BondEnd(id) => bonds::bond_end_event(&mut *conn, id)
            .await?
            .as_ref()
            .and_then(bond_end),
        CandidateKey::Coupon(id) => bonds::coupon_event(&mut *conn, id)
            .await?
            .as_ref()
            .and_then(coupon),
        CandidateKey::Div(id) => dividends::suggestion_receipt(&mut *conn, id)
            .await?
            .as_ref()
            .and_then(dividend),
        CandidateKey::Ibkr(id) => ibkr_store::transfer_event(&mut *conn, id)
            .await?
            .as_ref()
            .and_then(ibkr),
        CandidateKey::Trade(_) | CandidateKey::AiaPay(_) | CandidateKey::PoolInput => {
            unreachable!("{key} candidates are suggestion-read only, never service-written")
        }
    };
    if let Some(candidate) = candidate {
        months::record_candidate(conn, &candidate).await?;
    }
    Ok(())
}

/// Undo the money move recorded for `key` — the stored credit/debit
/// reversal (`reverse`/`refund`) or a 轉入's shift pair — then retire the
/// month item and its dismissal tombstones in whichever month they sit.
/// A `DepEnd` retires only: a received deposit can't be deleted, so no
/// reversal exists for it.
pub(crate) async fn unrecord(
    conn: &mut sqlx::SqliteConnection,
    key: &CandidateKey,
    now: &str,
) -> Result<(), StoreError> {
    match *key {
        CandidateKey::DepStart(id) => {
            let debit = deposits::load_debit(&mut *conn, id).await?;
            cash_movement::refund(conn, debit, now).await?;
        }
        CandidateKey::DepEnd(_) => {}
        CandidateKey::BondEnd(id) => {
            let credit = bonds::bond_credit(&mut *conn, id).await?;
            cash_movement::reverse(conn, credit, now).await?;
        }
        CandidateKey::Coupon(id) => {
            let credit = bonds::coupon_credit(&mut *conn, id).await?;
            cash_movement::reverse(conn, credit, now).await?;
        }
        CandidateKey::Div(id) => {
            let credit = dividends::credit(&mut *conn, id).await?;
            cash_movement::reverse(conn, credit, now).await?;
        }
        CandidateKey::Ibkr(id) => {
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
        CandidateKey::Trade(_) | CandidateKey::AiaPay(_) | CandidateKey::PoolInput => {
            unreachable!("{key} candidates are suggestion-read only, never service-written")
        }
    }
    months::retire_candidate(conn, key).await
}

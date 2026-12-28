//! AIA policies: the policy write seam plus the event ledger — a
//! payment/withdrawal event applies its derived effects to the policy in the
//! same transaction it is recorded in, and deleting it undoes them — the
//! same apply/undo shape as `service::deposits`.

use serde::Serialize;
use sqlx::SqlitePool;

use crate::calc::{
    AiaPolicyFacts, AiaPolicyInput, AiaTotals, ValidatedAiaEvent, aia_totals, apply_aia_payment,
    apply_aia_withdrawal, next_premium_due, undo_aia_event_amount, validate_aia_policy,
};
use crate::models::{AiaEvent, AiaEventKind, AiaPolicy, AiaPolicyPatch, NewAiaPolicy};
use crate::patch::{merge_num, merge_text};
use crate::service::ServiceError;
use crate::store::{StoreError, aia, now_timestamp, settings, stored_date, today};

/// A stored `next_pay_date`/`event_date` the DB could not parse is a data
/// problem, not a request one — `Corrupt`, which the route maps to 409.
fn parse_day(date: &str) -> Result<chrono::NaiveDate, StoreError> {
    stored_date("date", date)
}

/// A policy with its payment/withdrawal history attached.
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct PolicyWithEvents {
    #[serde(flatten)]
    pub policy: AiaPolicy,
    pub events: Vec<AiaEvent>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct AiaSummaryResponse {
    pub today: String,
    /// The manual USD→HKD rate; HKD figures are absent while it is unset.
    pub rate: Option<f64>,
    /// Earliest premium-due date still ahead — the premium the user owes next.
    pub next_premium_due: Option<String>,
    /// The section's free-text note (`aia.note` in `app_meta`).
    pub note: Option<String>,
    pub totals: AiaTotals,
    pub policies: Vec<PolicyWithEvents>,
}

/// The AIA page read model — every figure derived from the stored rows on
/// each read.
pub async fn summary(pool: &SqlitePool) -> Result<AiaSummaryResponse, StoreError> {
    let today = today();
    let policies = aia::load_all_policies(pool).await?;
    let rate = crate::store::fx::usd_rate(pool).await?;
    let facts: Vec<AiaPolicyFacts> = policies.iter().map(aia::facts_of).collect();
    let totals = aia_totals(&facts, rate);
    let next_due = next_premium_due(
        policies
            .iter()
            .filter_map(|policy| policy.next_pay_date.as_deref())
            .map(parse_day)
            .collect::<Result<Vec<_>, _>>()?
            .into_iter(),
        today,
    );

    let mut with_events = Vec::with_capacity(policies.len());
    for policy in policies {
        let events = aia::load_policy_events(pool, policy.id).await?;
        with_events.push(PolicyWithEvents { policy, events });
    }

    let note = settings::aia_note(pool).await?;
    Ok(AiaSummaryResponse {
        today: today.to_string(),
        rate,
        next_premium_due: next_due.map(|date| date.to_string()),
        note,
        totals,
        policies: with_events,
    })
}

/// Create a policy: validate, then insert at the next `sort_order`. Returns
/// the stored row.
pub async fn create(pool: &SqlitePool, body: &NewAiaPolicy) -> Result<AiaPolicy, ServiceError> {
    let validated = validate_aia_policy(&AiaPolicyInput {
        label: &body.label,
        policy_no: body.policy_no.as_deref(),
        next_pay_date: body.next_pay_date.as_deref(),
        premium_usd: body.premium_usd,
        value_usd: body.value_usd,
        remaining_years: body.remaining_years,
        withdrew_usd: body.withdrew_usd,
        note: body.note.as_deref(),
        link: body.link.as_deref(),
        excluded: body.excluded,
        in_account: body.in_account,
    })
    .map_err(ServiceError::Validation)?;

    let sort_order = aia::next_sort_order(pool).await?;
    let id = aia::insert_policy(pool, &validated, sort_order).await?;
    Ok(aia::load_policy(pool, id).await?)
}

/// Patch a policy: load (`Err(NotFound)` while `id` names no policy), merge,
/// validate, write, and return the reloaded row. A new reported `value_usd`
/// restamps `value_updated_at`, like a new manual price on a stock.
pub async fn update(
    pool: &SqlitePool,
    id: i64,
    patch: &AiaPolicyPatch,
) -> Result<AiaPolicy, ServiceError> {
    let existing = aia::load_policy(pool, id).await?;

    let label = patch.label.clone().unwrap_or(existing.label);
    let policy_no = merge_text(patch.policy_no.clone(), existing.policy_no);
    let next_pay_date = merge_text(patch.next_pay_date.clone(), existing.next_pay_date);
    let premium_usd = patch.premium_usd.unwrap_or(existing.premium_usd);
    let value_usd = patch.value_usd.unwrap_or(existing.value_usd);
    let remaining_years = merge_num(patch.remaining_years, existing.remaining_years);
    let withdrew_usd = patch.withdrew_usd.unwrap_or(existing.withdrew_usd);
    let note = merge_text(patch.note.clone(), existing.note);
    let link = merge_text(patch.link.clone(), existing.link);
    let excluded = patch.excluded.unwrap_or(existing.excluded);
    let in_account = patch.in_account.unwrap_or(existing.in_account);

    let validated = validate_aia_policy(&AiaPolicyInput {
        label: &label,
        policy_no: policy_no.as_deref(),
        next_pay_date: next_pay_date.as_deref(),
        premium_usd,
        value_usd,
        remaining_years,
        withdrew_usd,
        note: note.as_deref(),
        link: link.as_deref(),
        excluded,
        in_account,
    })
    .map_err(ServiceError::Validation)?;

    // A new current value is like a new manual price: restamp its timestamp.
    #[expect(
        clippy::float_cmp,
        reason = "any stored-vs-input difference restamps the timestamp"
    )]
    let value_updated_at = if patch.value_usd.is_some() && value_usd != existing.value_usd {
        Some(now_timestamp())
    } else {
        existing.value_updated_at
    };

    aia::update_policy(pool, id, &validated, &value_updated_at).await?;

    Ok(aia::load_policy(pool, id).await?)
}

/// Delete a policy and its events. `Err(NotFound)` while `id` names no
/// policy.
pub async fn remove(pool: &SqlitePool, id: i64) -> Result<(), ServiceError> {
    aia::load_policy(pool, id).await?;
    aia::delete_with_events(pool, id).await?;
    Ok(())
}

/// Store the section's free-text note (`aia.note` in `app_meta`) — `None` or
/// blank clears the key. Returns the stored note.
pub async fn set_note(
    pool: &SqlitePool,
    note: Option<&str>,
) -> Result<Option<String>, ServiceError> {
    settings::set_aia_note(pool, note).await?;
    Ok(settings::aia_note(pool).await?)
}

/// Record an event and apply its effects to the policy in one transaction: a
/// payment snapshots the policy's `next_pay_date`/`remaining_years` onto the
/// event (so a later delete can restore them) then adds the amount and rolls
/// the due date forward; a withdrawal just accumulates. `Err(NotFound)` while
/// `policy_id` names no policy.
pub async fn create_event(
    pool: &SqlitePool,
    policy_id: i64,
    validated: &ValidatedAiaEvent,
    note: Option<&str>,
) -> Result<AiaEvent, ServiceError> {
    let mut tx = pool.begin().await.map_err(StoreError::from)?;
    let policy = aia::row_to_policy(&aia::policy_row(&mut *tx, policy_id).await?)?;

    let (prev_next_pay_date, prev_remaining_years) = match validated.kind {
        AiaEventKind::Payment => (policy.next_pay_date.clone(), policy.remaining_years),
        AiaEventKind::Withdrawal => (None, None),
    };

    let now = now_timestamp();
    let id = aia::insert_event(
        &mut tx,
        &aia::AiaEventFields {
            policy_id,
            kind: validated.kind.as_str(),
            event_date: &validated.event_date,
            amount_usd: validated.amount_usd,
            note,
            prev_next_pay_date: prev_next_pay_date.as_deref(),
            prev_remaining_years,
            now: &now,
        },
    )
    .await?;

    match validated.kind {
        AiaEventKind::Payment => {
            let current_next = policy.next_pay_date.as_deref().map(parse_day).transpose()?;
            let submitted_next = validated
                .next_pay_date
                .as_deref()
                .map(parse_day)
                .transpose()?;
            let outcome = apply_aia_payment(
                policy.premium_usd,
                policy.remaining_years,
                current_next,
                validated.amount_usd,
                submitted_next,
            );
            aia::apply_payment_to_policy(
                &mut tx,
                policy_id,
                outcome.premium_usd,
                outcome.remaining_years,
                outcome.next_pay_date.map(|date| date.to_string()),
                &now,
            )
            .await?;
        }
        AiaEventKind::Withdrawal => {
            let withdrew = apply_aia_withdrawal(policy.withdrew_usd, validated.amount_usd);
            aia::apply_withdrawal_to_policy(&mut tx, policy_id, withdrew, &now).await?;
        }
    }

    tx.commit().await.map_err(StoreError::from)?;
    Ok(aia::load_event(pool, id).await?)
}

/// Delete an event and undo it in one transaction: the amount leaves its
/// cumulative field and the policy fields the event recorded snap back.
/// `Err(NotFound)` while `id` names no event.
pub async fn remove_event(pool: &SqlitePool, id: i64) -> Result<(), ServiceError> {
    let mut tx = pool.begin().await.map_err(StoreError::from)?;
    let event = aia::event_row(&mut tx, id).await?;
    let policy = aia::event_policy_row(&mut tx, event.policy_id).await?;
    let now = now_timestamp();

    match event.kind {
        AiaEventKind::Payment => {
            aia::apply_payment_to_policy(
                &mut tx,
                event.policy_id,
                undo_aia_event_amount(policy.premium_usd, event.amount_usd),
                event.prev_remaining_years,
                event.prev_next_pay_date.clone(),
                &now,
            )
            .await?;
        }
        AiaEventKind::Withdrawal => {
            aia::apply_withdrawal_to_policy(
                &mut tx,
                event.policy_id,
                undo_aia_event_amount(policy.withdrew_usd, event.amount_usd),
                &now,
            )
            .await?;
        }
    }

    aia::delete_event(&mut tx, id).await?;
    tx.commit().await.map_err(StoreError::from)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn policy(pool: &SqlitePool) -> i64 {
        let now = now_timestamp();
        sqlx::query_scalar(
            "INSERT INTO aia_policies (label, policy_no, next_pay_date, premium_usd, value_usd, \
             value_updated_at, remaining_years, withdrew_usd, note, link, excluded, in_account, \
             sort_order, created_at, updated_at) \
             VALUES ('P', NULL, '2030-01-01', 1000.0, 0.0, NULL, 5.0, 0.0, NULL, NULL, 0, 0, 0, ?, ?) \
             RETURNING id",
        )
        .bind(&now)
        .bind(&now)
        .fetch_one(pool)
        .await
        .expect("policy")
    }

    async fn figures(pool: &SqlitePool, id: i64) -> (f64, Option<f64>, Option<String>) {
        let policy = aia::row_to_policy(&aia::policy_row(pool, id).await.unwrap()).unwrap();
        (
            policy.premium_usd,
            policy.remaining_years,
            policy.next_pay_date,
        )
    }

    #[tokio::test]
    async fn payment_applies_its_effects_and_delete_undoes_them() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        let policy_id = policy(&pool).await;

        let validated = ValidatedAiaEvent {
            kind: AiaEventKind::Payment,
            event_date: "2026-01-10".to_string(),
            amount_usd: 100.0,
            next_pay_date: None,
        };
        let id = create_event(&pool, policy_id, &validated, None)
            .await
            .expect("event")
            .id;

        let (premium, years, next) = figures(&pool, policy_id).await;
        assert_eq!(premium, 1100.0);
        assert_eq!(years, Some(4.0));
        assert_eq!(next.as_deref(), Some("2031-01-01"));

        remove_event(&pool, id).await.expect("remove");
        let (premium, years, next) = figures(&pool, policy_id).await;
        assert_eq!(premium, 1000.0);
        assert_eq!(years, Some(5.0));
        assert_eq!(next.as_deref(), Some("2030-01-01"));
    }

    /// `value_updated_at` restamps only when a patch supplies a new
    /// `value_usd` — the same rule as a stock's `price_updated_at`.
    #[tokio::test]
    async fn update_restamps_value_updated_at_only_on_a_new_value() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        let policy_id = policy(&pool).await;
        assert_eq!(
            aia::load_policy(&pool, policy_id)
                .await
                .unwrap()
                .value_updated_at,
            None
        );

        // A new value stamps.
        let stamped = update(
            &pool,
            policy_id,
            &AiaPolicyPatch {
                value_usd: Some(500.0),
                ..Default::default()
            },
        )
        .await
        .expect("stamp");
        let stamp = stamped.value_updated_at.clone().expect("stamped");

        // The same value again preserves the stamp.
        let same = update(
            &pool,
            policy_id,
            &AiaPolicyPatch {
                value_usd: Some(500.0),
                ..Default::default()
            },
        )
        .await
        .expect("same value");
        assert_eq!(same.value_updated_at.as_deref(), Some(stamp.as_str()));

        // A patch without value_usd preserves it too.
        let untouched = update(
            &pool,
            policy_id,
            &AiaPolicyPatch {
                label: Some("P2".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("label only");
        assert_eq!(untouched.label, "P2");
        assert_eq!(untouched.value_updated_at.as_deref(), Some(stamp.as_str()));
    }

    /// Update/remove on an unknown id are `NotFound` with the route's message.
    #[tokio::test]
    async fn unknown_policy_ids_are_not_found() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        let err = update(&pool, 9999, &AiaPolicyPatch::default())
            .await
            .expect_err("update");
        assert_eq!(err.to_string(), "aia policy 9999 not found");

        let policy_id = policy(&pool).await;
        remove(&pool, policy_id).await.expect("remove");
        let err = remove(&pool, policy_id).await.expect_err("gone");
        assert_eq!(err.to_string(), format!("aia policy {policy_id} not found"));
    }

    /// The page note round-trips through `app_meta`; `None` clears the key.
    #[tokio::test]
    async fn set_note_round_trips_and_clears() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        assert_eq!(
            set_note(&pool, Some("paid yearly"))
                .await
                .unwrap()
                .as_deref(),
            Some("paid yearly")
        );
        assert_eq!(set_note(&pool, None).await.unwrap(), None);
    }
}

use serde::Serialize;
use sqlx::SqlitePool;

use crate::calc::{
    BondInput, CandidateKey, CouponInput, bond_end, coupon, validate_bond, validate_coupon,
};
use crate::models::{
    Bond, BondCoupon, BondCouponPatch, BondPatch, BondStatus, Currency, NewBond, NewBondCoupon,
};
use crate::patch::{merge_num, merge_text};
use crate::service::{ServiceError, cash_movement};
use crate::store::{StoreError, bonds, months, now_timestamp, today};

/// 債券!B1: Σ principal over active bonds, over already-loaded rows.
pub fn active_principal_of(bonds: &[Bond]) -> f64 {
    bonds
        .iter()
        .filter(|bond| bond.status == BondStatus::Active)
        .map(|bond| bond.principal)
        .sum()
}

/// 債券!B1 for callers that have not loaded the bonds (live month totals).
pub async fn active_principal(pool: &SqlitePool) -> Result<f64, StoreError> {
    Ok(active_principal_of(&bonds::load_all_bonds(pool).await?))
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct BondTotals {
    /// The sheet's `Total` cell: Σ principal over active bonds.
    pub active_principal: f64,
}

/// A bond with its coupon schedule attached.
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct BondWithCoupons {
    #[serde(flatten)]
    pub bond: Bond,
    pub coupons: Vec<BondCoupon>,
}

/// A coupon shown under 即將付息, carrying its bond's label.
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct UpcomingCoupon {
    pub bond_label: String,
    #[serde(flatten)]
    pub coupon: BondCoupon,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct BondSummaryResponse {
    /// The date the summary derived against; an active bond matured on or
    /// before it is 已到期未收.
    pub today: String,
    pub totals: BondTotals,
    /// Active bonds with their coupons, earliest maturity first.
    pub active: Vec<BondWithCoupons>,
    /// Matured bonds with their coupons, latest maturity first.
    pub matured: Vec<BondWithCoupons>,
    /// Non-received coupons across active bonds, earliest pay_date first.
    pub upcoming_coupons: Vec<UpcomingCoupon>,
}

/// The 債券 page read model — every figure derived from the stored rows on
/// each read.
pub async fn summary(pool: &SqlitePool) -> Result<BondSummaryResponse, StoreError> {
    let today = today();
    let bonds = bonds::load_all_bonds(pool).await?;

    let active_principal = active_principal_of(&bonds);
    let mut active = Vec::new();
    let mut matured = Vec::new();
    let mut upcoming_coupons = Vec::new();

    for bond in bonds {
        let coupons = bonds::load_bond_coupons(pool, bond.id).await?;
        if bond.status == BondStatus::Active {
            for coupon in &coupons {
                if coupon.received_amount.is_none() {
                    upcoming_coupons.push(UpcomingCoupon {
                        bond_label: bond.label.clone(),
                        coupon: coupon.clone(),
                    });
                }
            }
            active.push(BondWithCoupons { bond, coupons });
        } else {
            matured.push(BondWithCoupons { bond, coupons });
        }
    }

    active.sort_by(|a, b| {
        a.bond
            .maturity_date
            .cmp(&b.bond.maturity_date)
            .then(a.bond.sort_order.cmp(&b.bond.sort_order))
    });
    matured.sort_by(|a, b| {
        b.bond
            .maturity_date
            .cmp(&a.bond.maturity_date)
            .then(b.bond.sort_order.cmp(&a.bond.sort_order))
    });
    upcoming_coupons.sort_by(|a, b| a.coupon.pay_date.cmp(&b.coupon.pay_date));

    Ok(BondSummaryResponse {
        today: today.to_string(),
        totals: BondTotals { active_principal },
        active,
        matured,
        upcoming_coupons,
    })
}

/// What a `POST /api/bonds/{id}/receive` body resolves to once the route
/// maps it.
pub struct ReceiveInput {
    pub received_at: String,
    /// Whether the principal banks into a cash account.
    pub bank_in: bool,
    /// The chosen account; `None` falls back to the currency default.
    pub account_id: Option<i64>,
    /// The credited amount; the route defaults it to the principal.
    pub credit_amount: f64,
}

/// 收訖 the bond's principal return — one transaction: mark received,
/// credit the amount into a cash account, and record the maturity month's
/// `bond-end` item at the credited amount (the principal when nothing was
/// credited). `Err(Conflict)` on an already-received bond.
pub async fn receive(pool: &SqlitePool, id: i64, input: &ReceiveInput) -> Result<(), ServiceError> {
    let bond = bonds::load_bond(pool, id).await?;
    if bond.received_at.is_some() {
        return Err(ServiceError::Conflict(format!(
            "bond {id} is already received"
        )));
    }
    let now = now_timestamp();
    let mut tx = pool.begin().await.map_err(StoreError::from)?;
    let credit = cash_movement::credit(
        &mut tx,
        Currency::Hkd,
        input.credit_amount,
        input.bank_in,
        input.account_id,
        &now,
    )
    .await?;
    bonds::mark_received(&mut tx, id, &input.received_at, credit, &now).await?;
    // The bond-end Candidate rebuilds from the stored row — same event shape
    // the suggestion read.
    if let Some(event) = bonds::bond_end_event(&mut tx, id).await?
        && let Some(candidate) = bond_end(&event)
    {
        months::record_candidate(&mut tx, &candidate).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Create a bond: validate, take the next `sort_order`, insert (a past
/// `maturity_date` auto-receives), and return the stored row.
pub async fn create(pool: &SqlitePool, body: &NewBond) -> Result<Bond, ServiceError> {
    let validated = validate_bond(BondInput {
        label: &body.label,
        issue_no: body.issue_no.as_deref(),
        principal: body.principal,
        maturity_date: &body.maturity_date,
    })
    .map_err(ServiceError::Validation)?;

    let sort_order = bonds::next_sort_order(pool).await?;
    let id = bonds::insert_bond(pool, &validated, sort_order, body).await?;
    Ok(bonds::load_bond(pool, id).await?)
}

/// Update a bond: load (`Err(NotFound)` while `id` names no bond), merge the
/// patch fields, validate, write, and return the reloaded row.
pub async fn update(pool: &SqlitePool, id: i64, patch: &BondPatch) -> Result<Bond, ServiceError> {
    let existing = bonds::load_bond(pool, id).await?;

    let label = patch.label.clone().unwrap_or(existing.label);
    let issue_no = merge_text(patch.issue_no.clone(), existing.issue_no);
    let note = merge_text(patch.note.clone(), existing.note);
    let principal = patch.principal.unwrap_or(existing.principal);
    let maturity_date = patch
        .maturity_date
        .clone()
        .unwrap_or(existing.maturity_date);

    let validated = validate_bond(BondInput {
        label: &label,
        issue_no: issue_no.as_deref(),
        principal,
        maturity_date: &maturity_date,
    })
    .map_err(ServiceError::Validation)?;

    bonds::update_bond(pool, id, &validated, &note).await?;

    Ok(bonds::load_bond(pool, id).await?)
}

/// Create a coupon: the parent bond must exist (`Err(NotFound)` otherwise),
/// then validate, insert, and return the stored row.
pub async fn create_coupon(
    pool: &SqlitePool,
    body: &NewBondCoupon,
) -> Result<BondCoupon, ServiceError> {
    bonds::load_bond(pool, body.bond_id).await?;
    let validated = validate_coupon(CouponInput {
        pay_date: &body.pay_date,
        fixing_date: body.fixing_date.as_deref(),
        annual_rate: body.annual_rate,
        per_10k: body.per_10k,
        received_amount: body.received_amount,
    })
    .map_err(ServiceError::Validation)?;

    let id = bonds::insert_coupon(pool, &validated, body).await?;
    Ok(bonds::load_coupon(pool, id).await?)
}

/// The coupon PATCH transition: load (`Err(NotFound)` while `id` names no
/// coupon), merge the patch fields — a repointed `bond_id` must name an
/// existing bond — validate, then one transaction: the row update plus the
/// (received_amount before, after) pair driving credit vs reversal and the
/// `coupon:<id>` month item. Returns the reloaded row.
pub async fn update_coupon(
    pool: &SqlitePool,
    id: i64,
    patch: &BondCouponPatch,
) -> Result<BondCoupon, ServiceError> {
    let existing = bonds::load_coupon(pool, id).await?;

    let bond_id = patch.bond_id.unwrap_or(existing.bond_id);
    bonds::load_bond(pool, bond_id).await?;
    let pay_date = patch.pay_date.clone().unwrap_or(existing.pay_date);
    let fixing_date = merge_text(patch.fixing_date.clone(), existing.fixing_date);
    let annual_rate = merge_num(patch.annual_rate, existing.annual_rate);
    let per_10k = merge_num(patch.per_10k, existing.per_10k);
    let received_amount = merge_num(patch.received_amount, existing.received_amount);
    let note = merge_text(patch.note.clone(), existing.note);

    let validated = validate_coupon(CouponInput {
        pay_date: &pay_date,
        fixing_date: fixing_date.as_deref(),
        annual_rate,
        per_10k,
        received_amount,
    })
    .map_err(ServiceError::Validation)?;

    let now = now_timestamp();
    let mut tx = pool.begin().await.map_err(StoreError::from)?;
    bonds::update_coupon(&mut tx, id, bond_id, &validated, &note, &now).await?;

    // 收訖: received_amount NULL → set banks the amount into the chosen or
    // default HKD account and records the coupon:<id> month item; clearing it
    // reverses the credit and retires the item in whichever month it sits.
    let credited_before = bonds::coupon_credit(&mut tx, id).await?;
    match (existing.received_amount, validated.received_amount) {
        (None, Some(amount)) => {
            let credit = cash_movement::credit(
                &mut tx,
                Currency::Hkd,
                amount,
                patch.bank_in.unwrap_or(true),
                patch.account_id,
                &now,
            )
            .await?;
            bonds::set_coupon_credit(&mut tx, id, credit).await?;
            if let Some(event) = bonds::coupon_event(&mut tx, id).await?
                && let Some(candidate) = coupon(&event)
            {
                months::record_candidate(&mut tx, &candidate).await?;
            }
        }
        (Some(_), None) => {
            cash_movement::reverse(&mut tx, credited_before, &now).await?;
            bonds::set_coupon_credit(&mut tx, id, None).await?;
            months::retire_candidate(&mut tx, &CandidateKey::Coupon(id)).await?;
        }
        _ => {}
    }
    tx.commit().await?;

    Ok(bonds::load_coupon(pool, id).await?)
}

/// Delete a coupon in one transaction: reverse any recorded credit (a
/// since-deleted account is skipped), retire the `coupon:<id>` month item
/// and its dismissal tombstones in whichever month they sit, then remove
/// the row. `Err(NotFound)` while `id` names no coupon.
pub async fn delete_coupon(pool: &SqlitePool, id: i64) -> Result<(), StoreError> {
    let now = now_timestamp();
    let mut tx = pool.begin().await?;
    let credit = bonds::coupon_credit(&mut tx, id).await?;
    cash_movement::reverse(&mut tx, credit, &now).await?;
    months::retire_candidate(&mut tx, &CandidateKey::Coupon(id)).await?;
    bonds::delete_coupon(&mut tx, id).await?;
    tx.commit().await?;
    Ok(())
}

/// Delete a bond and its coupons in one transaction: reverse the recorded
/// principal credit and every child coupon's recorded credit (since-deleted
/// accounts skipped), retire the `bond-end:<id>` item and every child
/// `coupon:<cid>` item plus their dismissal tombstones in whichever month
/// they sit, then remove the rows. `Err(NotFound)` while `id` names no bond.
pub async fn delete(pool: &SqlitePool, id: i64) -> Result<(), StoreError> {
    let now = now_timestamp();
    let mut tx = pool.begin().await?;
    let bond_credit = bonds::bond_credit(&mut tx, id).await?;
    let coupons = bonds::coupon_credits_for_bond(&mut tx, id).await?;
    cash_movement::reverse(&mut tx, bond_credit, &now).await?;
    months::retire_candidate(&mut tx, &CandidateKey::BondEnd(id)).await?;
    for (coupon_id, credit) in coupons {
        cash_movement::reverse(&mut tx, credit, &now).await?;
        months::retire_candidate(&mut tx, &CandidateKey::Coupon(coupon_id)).await?;
    }
    bonds::delete_with_coupons(&mut tx, id).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connect_memory;
    use chrono::Datelike;
    use std::collections::HashSet;

    fn this_month() -> chrono::NaiveDate {
        let today = today();
        chrono::NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap()
    }

    /// The suggestion the month read shows for one key.
    async fn suggestion_of(
        pool: &SqlitePool,
        month: chrono::NaiveDate,
        auto_key: &str,
    ) -> crate::models::MonthSuggestion {
        let events = crate::service::months::load_events(pool, month)
            .await
            .unwrap();
        let suggestions = crate::calc::build_suggestions(
            &month.to_string(),
            &events,
            &HashSet::new(),
            &HashSet::new(),
        );
        suggestions
            .into_iter()
            .find(|suggestion| suggestion.auto_key == auto_key)
            .unwrap_or_else(|| panic!("no suggestion {auto_key}"))
    }

    /// A maturing bond suggests `bond-end:<id>` at its principal; 收訖 at the
    /// same figure stores the identical item.
    #[tokio::test]
    async fn parity_bond_end() {
        use crate::models::MonthItemCategory;
        let pool = connect_memory().await.expect("memory db");
        let month = this_month();
        seed_month(&pool, &month.to_string()).await;
        let id = seed_bond(
            &pool,
            "silver bond",
            100000.0,
            &format!("{}-15", &month.to_string()[..7]),
        )
        .await;

        let suggestion = suggestion_of(&pool, month, &format!("bond-end:{id}")).await;
        assert_eq!(suggestion.category, MonthItemCategory::Adjustment);
        assert_eq!(suggestion.label.as_deref(), Some("silver bond"));
        assert_eq!(suggestion.amount, 100000.0);

        receive(
            &pool,
            id,
            &ReceiveInput {
                received_at: today().to_string(),
                bank_in: false,
                account_id: None,
                credit_amount: 100000.0,
            },
        )
        .await
        .unwrap();
        let (item_month, category, label, amount): (String, String, String, f64) = sqlx::query_as(
            "SELECT month, category, label, amount FROM month_items WHERE auto_key = ?",
        )
        .bind(format!("bond-end:{id}"))
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            (
                item_month.as_str(),
                category.as_str(),
                label.as_str(),
                amount
            ),
            (
                month.to_string().as_str(),
                "adjustment",
                "silver bond",
                100000.0
            )
        );
    }

    /// A pending coupon suggests at its expected figure; 收訖 at that figure
    /// stores the identical item.
    #[tokio::test]
    async fn parity_coupon() {
        use crate::models::MonthItemCategory;
        let pool = connect_memory().await.expect("memory db");
        let month = this_month();
        seed_month(&pool, &month.to_string()).await;
        let bond_id = seed_bond(&pool, "silver bond", 100000.0, "2100-01-15").await;
        let pay_date = format!("{}-15", &month.to_string()[..7]);
        let coupon_id: i64 = sqlx::query_scalar(
            "INSERT INTO bond_coupons (bond_id, pay_date, annual_rate, per_10k, \
             created_at, updated_at) \
             VALUES (?, ?, 0.04, 200.0, \
             '2026-01-01T00:00:00', '2026-01-01T00:00:00') RETURNING id",
        )
        .bind(bond_id)
        .bind(&pay_date)
        .fetch_one(&pool)
        .await
        .unwrap();

        let suggestion = suggestion_of(&pool, month, &format!("coupon:{coupon_id}")).await;
        assert_eq!(suggestion.category, MonthItemCategory::Adjustment);
        assert_eq!(suggestion.label.as_deref(), Some("silver bond"));
        assert_eq!(suggestion.amount, 2000.0);

        update_coupon(
            &pool,
            coupon_id,
            &BondCouponPatch {
                received_amount: Some(Some(2000.0)),
                bank_in: Some(false),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let (item_month, category, label, amount): (String, String, String, f64) = sqlx::query_as(
            "SELECT month, category, label, amount FROM month_items WHERE auto_key = ?",
        )
        .bind(format!("coupon:{coupon_id}"))
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            (
                item_month.as_str(),
                category.as_str(),
                label.as_str(),
                amount
            ),
            (
                month.to_string().as_str(),
                "adjustment",
                "silver bond",
                2000.0
            )
        );
    }

    /// A matured bond inserted straight into the table stays unreceived —
    /// `insert_bond` would auto-receive the past maturity_date.
    async fn seed_matured_unreceived(pool: &SqlitePool) -> i64 {
        sqlx::query_scalar(
            "INSERT INTO bonds (label, issue_no, principal, maturity_date, sort_order, \
             created_at, updated_at) \
             VALUES ('silver bond', '03GB2710R', 50000, '2020-01-01', 1, \
             '2026-01-01T00:00:00', '2026-01-01T00:00:00') RETURNING id",
        )
        .fetch_one(pool)
        .await
        .unwrap()
    }

    /// One unpaid coupon on the bond — it stays in upcoming_coupons while the
    /// bond is active.
    async fn seed_unpaid_coupon(pool: &SqlitePool, bond_id: i64) {
        sqlx::query(
            "INSERT INTO bond_coupons (bond_id, pay_date, annual_rate, per_10k, \
             created_at, updated_at) \
             VALUES (?, '2020-06-01', 0.04, 200.0, \
             '2026-01-01T00:00:00', '2026-01-01T00:00:00')",
        )
        .bind(bond_id)
        .execute(pool)
        .await
        .unwrap();
    }

    async fn seed_month(pool: &SqlitePool, month: &str) {
        sqlx::query("INSERT INTO month_stats (month, created_at, updated_at) VALUES (?, ?, ?)")
            .bind(month)
            .bind("2026-01-01T00:00:00")
            .bind("2026-01-01T00:00:00")
            .execute(pool)
            .await
            .unwrap();
    }

    async fn seed_bank(pool: &SqlitePool) -> i64 {
        sqlx::query_scalar(
            "INSERT INTO cash_accounts (label, currency, role, amount, is_default_receipt, \
             sort_order, updated_at) VALUES ('HS', 'HKD', 'bank', 0.0, 1, 1, \
             '2026-01-01T00:00:00') RETURNING id",
        )
        .fetch_one(pool)
        .await
        .unwrap()
    }

    async fn seed_bond(pool: &SqlitePool, label: &str, principal: f64, maturity: &str) -> i64 {
        sqlx::query_scalar(
            "INSERT INTO bonds (label, issue_no, principal, maturity_date, sort_order, \
             created_at, updated_at) VALUES (?, 'x', ?, ?, 1, \
             '2026-01-01T00:00:00', '2026-01-01T00:00:00') RETURNING id",
        )
        .bind(label)
        .bind(principal)
        .bind(maturity)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    async fn bond_end_item(pool: &SqlitePool, id: i64) -> Option<(String, f64)> {
        sqlx::query_as("SELECT month, amount FROM month_items WHERE auto_key = ?")
            .bind(format!("bond-end:{id}"))
            .fetch_optional(pool)
            .await
            .unwrap()
    }

    /// 收訖 records the maturity month's `bond-end:<id>` item at the credited
    /// amount; with `bank_in` off nothing is credited and the item records
    /// the principal instead.
    #[tokio::test]
    async fn receive_records_bond_end_at_the_credited_amount() {
        let pool = connect_memory().await.expect("memory db");
        seed_month(&pool, "2099-10-01").await;
        seed_bank(&pool).await;
        let id = seed_bond(&pool, "silver bond", 100000.0, "2099-10-15").await;

        receive(
            &pool,
            id,
            &ReceiveInput {
                received_at: today().to_string(),
                bank_in: true,
                account_id: None,
                credit_amount: 99500.0,
            },
        )
        .await
        .unwrap();
        assert_eq!(
            bond_end_item(&pool, id).await,
            Some(("2099-10-01".to_string(), 99500.0))
        );

        let id = seed_bond(&pool, "green bond", 100000.0, "2099-10-20").await;
        receive(
            &pool,
            id,
            &ReceiveInput {
                received_at: today().to_string(),
                bank_in: false,
                account_id: None,
                credit_amount: 100000.0,
            },
        )
        .await
        .unwrap();
        assert_eq!(
            bond_end_item(&pool, id).await,
            Some(("2099-10-01".to_string(), 100000.0))
        );
    }

    /// Moving a coupon's `pay_date` and clearing `received_amount` in one
    /// PATCH retires the `coupon:<id>` item in whichever month it sits.
    #[tokio::test]
    async fn clearing_after_the_pay_date_moved_leaves_no_item() {
        let pool = connect_memory().await.expect("memory db");
        seed_month(&pool, "2099-10-01").await;
        seed_month(&pool, "2099-11-01").await;
        let bond_id = seed_bond(&pool, "silver bond", 100000.0, "2100-01-15").await;
        let coupon_id: i64 = sqlx::query_scalar(
            "INSERT INTO bond_coupons (bond_id, pay_date, annual_rate, per_10k, \
             created_at, updated_at) \
             VALUES (?, '2099-10-15', 0.04, 200.0, \
             '2026-01-01T00:00:00', '2026-01-01T00:00:00') RETURNING id",
        )
        .bind(bond_id)
        .fetch_one(&pool)
        .await
        .unwrap();

        // 收訖 stores the item in 2099-10.
        update_coupon(
            &pool,
            coupon_id,
            &BondCouponPatch {
                received_amount: Some(Some(1000.0)),
                bank_in: Some(false),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let (month, amount): (String, f64) =
            sqlx::query_as("SELECT month, amount FROM month_items WHERE auto_key = ?")
                .bind(format!("coupon:{coupon_id}"))
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!((month.as_str(), amount), ("2099-10-01", 1000.0));

        // One PATCH moves the pay date and clears the receipt: the item
        // retires from 2099-10, not the new month.
        update_coupon(
            &pool,
            coupon_id,
            &BondCouponPatch {
                pay_date: Some("2099-11-20".to_string()),
                received_amount: Some(None),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM month_items WHERE auto_key = ?")
            .bind(format!("coupon:{coupon_id}"))
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }

    #[tokio::test]
    async fn matured_unreceived_bond_counts_until_received() {
        let pool = connect_memory().await.expect("memory db");
        let id = seed_matured_unreceived(&pool).await;
        seed_unpaid_coupon(&pool, id).await;

        // Past maturity but unreceived: still active everywhere.
        let response = summary(&pool).await.expect("summary");
        assert_eq!(response.totals.active_principal, 50000.0);
        assert_eq!(response.active.len(), 1);
        assert_eq!(response.active[0].bond.id, id);
        assert!(response.matured.is_empty());
        assert_eq!(response.upcoming_coupons.len(), 1);
        assert_eq!(response.upcoming_coupons[0].coupon.pay_date, "2020-06-01");

        let listed = bonds::list(&pool, Some(false), false)
            .await
            .expect("active list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, id);

        receive(
            &pool,
            id,
            &ReceiveInput {
                received_at: today().to_string(),
                bank_in: true,
                account_id: None,
                credit_amount: 50000.0,
            },
        )
        .await
        .expect("received");

        let response = summary(&pool).await.expect("summary");
        assert_eq!(response.totals.active_principal, 0.0);
        assert!(response.active.is_empty());
        assert_eq!(response.matured.len(), 1);
        assert!(response.upcoming_coupons.is_empty());

        let listed = bonds::list(&pool, Some(true), false)
            .await
            .expect("matured list");
        assert_eq!(listed.len(), 1);

        // Receipt is final: a second 收訖 conflicts.
        let err = receive(
            &pool,
            id,
            &ReceiveInput {
                received_at: today().to_string(),
                bank_in: true,
                account_id: None,
                credit_amount: 50000.0,
            },
        )
        .await
        .expect_err("second receive");
        assert!(matches!(err, ServiceError::Conflict(_)));
    }

    /// One coupon on the bond, returning its id.
    async fn seed_coupon(pool: &SqlitePool, bond_id: i64, pay_date: &str) -> i64 {
        sqlx::query_scalar(
            "INSERT INTO bond_coupons (bond_id, pay_date, annual_rate, per_10k, \
             created_at, updated_at) VALUES (?, ?, 0.04, 200.0, \
             '2026-01-01T00:00:00', '2026-01-01T00:00:00') RETURNING id",
        )
        .bind(bond_id)
        .bind(pay_date)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    async fn account_amount(pool: &SqlitePool, id: i64) -> f64 {
        sqlx::query_scalar("SELECT amount FROM cash_accounts WHERE id = ?")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    /// (month_items, dismissals) row counts for one auto_key.
    async fn key_rows(pool: &SqlitePool, auto_key: &str) -> (i64, i64) {
        let items: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM month_items WHERE auto_key = ?")
            .bind(auto_key)
            .fetch_one(pool)
            .await
            .unwrap();
        let dismissals: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM month_item_dismissals WHERE auto_key = ?")
                .bind(auto_key)
                .fetch_one(pool)
                .await
                .unwrap();
        (items, dismissals)
    }

    async fn seed_dismissal(pool: &SqlitePool, month: &str, auto_key: &str) {
        sqlx::query(
            "INSERT INTO month_item_dismissals (month, auto_key, created_at) \
             VALUES (?, ?, '2026-01-01T00:00:00')",
        )
        .bind(month)
        .bind(auto_key)
        .execute(pool)
        .await
        .unwrap();
    }

    /// A stored month_items row as if the key's suggestion was accepted.
    async fn seed_item(pool: &SqlitePool, month: &str, auto_key: &str) {
        sqlx::query(
            "INSERT INTO month_items (month, category, label, amount, auto_key, created_at) \
             VALUES (?, 'adjustment', 'seeded', 1.0, ?, '2026-01-01T00:00:00')",
        )
        .bind(month)
        .bind(auto_key)
        .execute(pool)
        .await
        .unwrap();
    }

    async fn receive_coupon(pool: &SqlitePool, _bond_id: i64, coupon_id: i64, amount: f64) {
        update_coupon(
            pool,
            coupon_id,
            &BondCouponPatch {
                received_amount: Some(Some(amount)),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    }

    /// Deleting a received coupon reverses the recorded HKD credit and
    /// retires the `coupon:<id>` item plus every dismissal of the key.
    #[tokio::test]
    async fn delete_a_received_coupon_reverses_and_retires() {
        let pool = connect_memory().await.expect("memory db");
        seed_month(&pool, "2099-10-01").await;
        let hs = seed_bank(&pool).await;
        let bond_id = seed_bond(&pool, "silver bond", 100000.0, "2100-01-15").await;
        let coupon_id = seed_coupon(&pool, bond_id, "2099-10-15").await;

        receive_coupon(&pool, bond_id, coupon_id, 1000.0).await;
        assert_eq!(account_amount(&pool, hs).await, 1000.0);
        let key = format!("coupon:{coupon_id}");
        assert_eq!(key_rows(&pool, &key).await, (1, 0));
        seed_dismissal(&pool, "2099-11-01", &key).await;

        delete_coupon(&pool, coupon_id).await.unwrap();

        assert_eq!(account_amount(&pool, hs).await, 0.0);
        assert_eq!(key_rows(&pool, &key).await, (0, 0));
        assert!(matches!(
            bonds::load_coupon(&pool, coupon_id).await,
            Err(StoreError::NotFound(_))
        ));
    }

    /// Deleting an unreceived coupon still retires an accepted `coupon:<id>`
    /// item and its dismissal tombstones; no cash moves.
    #[tokio::test]
    async fn delete_an_unreceived_coupon_retires_the_key() {
        let pool = connect_memory().await.expect("memory db");
        seed_month(&pool, "2099-10-01").await;
        let hs = seed_bank(&pool).await;
        let bond_id = seed_bond(&pool, "silver bond", 100000.0, "2100-01-15").await;
        let coupon_id = seed_coupon(&pool, bond_id, "2099-10-15").await;
        let key = format!("coupon:{coupon_id}");
        seed_item(&pool, "2099-10-01", &key).await;
        seed_dismissal(&pool, "2099-11-01", &key).await;

        delete_coupon(&pool, coupon_id).await.unwrap();

        assert_eq!(account_amount(&pool, hs).await, 0.0);
        assert_eq!(key_rows(&pool, &key).await, (0, 0));
        assert!(matches!(
            bonds::load_coupon(&pool, coupon_id).await,
            Err(StoreError::NotFound(_))
        ));
    }

    /// Deleting a received coupon whose credited account was later removed
    /// touches no other account and still retires `coupon:<id>`.
    #[tokio::test]
    async fn delete_a_coupon_after_the_credited_account_was_removed() {
        let pool = connect_memory().await.expect("memory db");
        seed_month(&pool, "2099-10-01").await;
        let hs = seed_bank(&pool).await;
        let sc: i64 = sqlx::query_scalar(
            "INSERT INTO cash_accounts (label, currency, role, amount, is_default_receipt, \
             sort_order, updated_at) VALUES ('渣打', 'HKD', 'bank', 42.0, 0, 2, \
             '2026-01-01T00:00:00') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let bond_id = seed_bond(&pool, "silver bond", 100000.0, "2100-01-15").await;
        let coupon_id = seed_coupon(&pool, bond_id, "2099-10-15").await;

        receive_coupon(&pool, bond_id, coupon_id, 1000.0).await;
        assert_eq!(account_amount(&pool, hs).await, 1000.0);
        crate::store::cash_accounts::delete(&pool, hs)
            .await
            .unwrap();

        delete_coupon(&pool, coupon_id).await.unwrap();

        assert_eq!(account_amount(&pool, sc).await, 42.0);
        assert_eq!(
            key_rows(&pool, &format!("coupon:{coupon_id}")).await,
            (0, 0)
        );
        assert!(matches!(
            bonds::load_coupon(&pool, coupon_id).await,
            Err(StoreError::NotFound(_))
        ));
    }

    /// Deleting a received bond reverses the principal credit and every
    /// received child coupon's credit, retires `bond-end:<id>` and every
    /// child `coupon:<cid>` item and dismissal, and removes all the rows.
    #[tokio::test]
    async fn delete_a_received_bond_reverses_every_credit_and_retires_every_key() {
        let pool = connect_memory().await.expect("memory db");
        seed_month(&pool, "2099-10-01").await;
        seed_month(&pool, "2099-12-01").await;
        let hs = seed_bank(&pool).await;
        let bond_id = seed_bond(&pool, "silver bond", 100000.0, "2099-12-23").await;
        let received_id = seed_coupon(&pool, bond_id, "2099-10-15").await;
        let pending_id = seed_coupon(&pool, bond_id, "2099-12-15").await;

        receive(
            &pool,
            bond_id,
            &ReceiveInput {
                received_at: today().to_string(),
                bank_in: true,
                account_id: None,
                credit_amount: 100000.0,
            },
        )
        .await
        .unwrap();
        receive_coupon(&pool, bond_id, received_id, 1000.0).await;
        // The unreceived coupon still has an accepted item and a dismissal.
        let pending_key = format!("coupon:{pending_id}");
        seed_item(&pool, "2099-12-01", &pending_key).await;
        seed_dismissal(&pool, "2099-11-01", &pending_key).await;
        let bond_end_key = format!("bond-end:{bond_id}");
        seed_dismissal(&pool, "2099-11-01", &bond_end_key).await;
        assert_eq!(account_amount(&pool, hs).await, 101000.0);

        delete(&pool, bond_id).await.unwrap();

        assert_eq!(account_amount(&pool, hs).await, 0.0);
        for key in [bond_end_key, format!("coupon:{received_id}"), pending_key] {
            assert_eq!(key_rows(&pool, &key).await, (0, 0), "{key}");
        }
        assert!(matches!(
            bonds::load_bond(&pool, bond_id).await,
            Err(StoreError::NotFound(_))
        ));
        let coupons: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM bond_coupons WHERE bond_id = ?")
                .bind(bond_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(coupons, 0);
    }

    /// Deleting a received bond whose credited account was later removed
    /// touches no other account and still retires every key.
    #[tokio::test]
    async fn delete_a_bond_after_the_credited_account_was_removed() {
        let pool = connect_memory().await.expect("memory db");
        seed_month(&pool, "2099-10-01").await;
        seed_month(&pool, "2099-12-01").await;
        let hs = seed_bank(&pool).await;
        let sc: i64 = sqlx::query_scalar(
            "INSERT INTO cash_accounts (label, currency, role, amount, is_default_receipt, \
             sort_order, updated_at) VALUES ('渣打', 'HKD', 'bank', 42.0, 0, 2, \
             '2026-01-01T00:00:00') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let bond_id = seed_bond(&pool, "silver bond", 100000.0, "2099-12-23").await;
        let coupon_id = seed_coupon(&pool, bond_id, "2099-10-15").await;

        receive(
            &pool,
            bond_id,
            &ReceiveInput {
                received_at: today().to_string(),
                bank_in: true,
                account_id: None,
                credit_amount: 100000.0,
            },
        )
        .await
        .unwrap();
        receive_coupon(&pool, bond_id, coupon_id, 1000.0).await;
        assert_eq!(account_amount(&pool, hs).await, 101000.0);
        crate::store::cash_accounts::delete(&pool, hs)
            .await
            .unwrap();

        delete(&pool, bond_id).await.unwrap();

        assert_eq!(account_amount(&pool, sc).await, 42.0);
        for key in [format!("bond-end:{bond_id}"), format!("coupon:{coupon_id}")] {
            assert_eq!(key_rows(&pool, &key).await, (0, 0), "{key}");
        }
        assert!(matches!(
            bonds::load_bond(&pool, bond_id).await,
            Err(StoreError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn delete_unknown_bond_and_coupon_are_not_found() {
        let pool = connect_memory().await.expect("memory db");
        let err = delete(&pool, 9999).await.expect_err("unknown bond");
        assert!(matches!(err, StoreError::NotFound(_)));
        let err = delete_coupon(&pool, 9999)
            .await
            .expect_err("unknown coupon");
        assert!(matches!(err, StoreError::NotFound(_)));
    }

    fn new_bond() -> NewBond {
        NewBond {
            label: "silver bond".to_string(),
            issue_no: Some("03GB2710R".to_string()),
            principal: 50000.0,
            maturity_date: "2100-01-15".to_string(),
            note: None,
        }
    }

    fn new_coupon(bond_id: i64) -> NewBondCoupon {
        NewBondCoupon {
            bond_id,
            pay_date: "2099-10-15".to_string(),
            fixing_date: None,
            annual_rate: Some(0.04),
            per_10k: Some(200.0),
            received_amount: None,
            note: None,
        }
    }

    /// Create validates, numbers the sort order and returns the stored row.
    #[tokio::test]
    async fn create_validates_and_returns_the_bond() {
        let pool = connect_memory().await.expect("memory db");

        let bond = create(&pool, &new_bond()).await.expect("created");
        assert_eq!(bond.label, "silver bond");
        assert_eq!(bond.issue_no.as_deref(), Some("03GB2710R"));
        assert_eq!(bond.sort_order, 1);

        let second = create(
            &pool,
            &NewBond {
                label: "green bond".to_string(),
                ..new_bond()
            },
        )
        .await
        .expect("created");
        assert_eq!(second.sort_order, 2);

        let err = create(
            &pool,
            &NewBond {
                label: " ".to_string(),
                ..new_bond()
            },
        )
        .await
        .expect_err("blank label");
        assert!(matches!(err, ServiceError::Validation(_)));
    }

    /// Update merges the patch fields — absent keeps stored, `null` clears
    /// the nullable ones — and missing ids are `Err(NotFound)`.
    #[tokio::test]
    async fn update_merges_bond_fields() {
        let pool = connect_memory().await.expect("memory db");
        let bond = create(&pool, &new_bond()).await.expect("created");

        let patched = update(
            &pool,
            bond.id,
            &BondPatch {
                note: Some(Some("  watch  ".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect("patched");
        assert_eq!(patched.label, "silver bond");
        assert_eq!(patched.issue_no.as_deref(), Some("03GB2710R"));
        assert_eq!(patched.note.as_deref(), Some("watch"));

        let relabelled = update(
            &pool,
            bond.id,
            &BondPatch {
                label: Some("inflation bond".to_string()),
                issue_no: Some(None),
                principal: Some(80000.0),
                maturity_date: Some("2101-06-01".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("relabelled");
        assert_eq!(relabelled.label, "inflation bond");
        assert_eq!(relabelled.issue_no, None);
        assert_eq!(relabelled.principal, 80000.0);
        assert_eq!(relabelled.maturity_date, "2101-06-01");
        assert_eq!(relabelled.note.as_deref(), Some("watch"));

        let err = update(&pool, 9999, &BondPatch::default())
            .await
            .expect_err("unknown bond");
        assert!(matches!(err, ServiceError::Store(StoreError::NotFound(_))));
    }

    /// Coupon create requires the parent bond to exist.
    #[tokio::test]
    async fn create_coupon_requires_an_existing_bond() {
        let pool = connect_memory().await.expect("memory db");
        let bond = create(&pool, &new_bond()).await.expect("created");

        let coupon = create_coupon(&pool, &new_coupon(bond.id))
            .await
            .expect("created");
        assert_eq!(coupon.bond_id, bond.id);
        assert_eq!(coupon.pay_date, "2099-10-15");

        let err = create_coupon(&pool, &new_coupon(9999))
            .await
            .expect_err("unknown bond");
        assert!(matches!(err, ServiceError::Store(StoreError::NotFound(_))));
    }

    /// Coupon update merges the patch fields and a repoint must name an
    /// existing bond; a missing coupon id is `Err(NotFound)` first.
    #[tokio::test]
    async fn update_coupon_merges_fields_and_checks_the_repoint() {
        let pool = connect_memory().await.expect("memory db");
        let bond = create(&pool, &new_bond()).await.expect("created");
        let other = create(
            &pool,
            &NewBond {
                label: "green bond".to_string(),
                ..new_bond()
            },
        )
        .await
        .expect("created");
        let coupon = create_coupon(&pool, &new_coupon(bond.id))
            .await
            .expect("created");

        let patched = update_coupon(
            &pool,
            coupon.id,
            &BondCouponPatch {
                bond_id: Some(other.id),
                fixing_date: Some(Some("2099-10-01".to_string())),
                annual_rate: Some(Some(0.045)),
                note: Some(Some("reset".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect("repointed");
        assert_eq!(patched.bond_id, other.id);
        assert_eq!(patched.fixing_date.as_deref(), Some("2099-10-01"));
        assert_eq!(patched.annual_rate, Some(0.045));
        assert_eq!(patched.per_10k, Some(200.0));
        assert_eq!(patched.note.as_deref(), Some("reset"));

        let err = update_coupon(
            &pool,
            coupon.id,
            &BondCouponPatch {
                bond_id: Some(9999),
                ..Default::default()
            },
        )
        .await
        .expect_err("unknown bond");
        assert!(matches!(err, ServiceError::Store(StoreError::NotFound(_))));

        let err = update_coupon(&pool, 9999, &BondCouponPatch::default())
            .await
            .expect_err("unknown coupon");
        assert!(matches!(err, ServiceError::Store(StoreError::NotFound(_))));
    }
}

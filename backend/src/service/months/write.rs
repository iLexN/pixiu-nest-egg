use sqlx::SqlitePool;

use crate::calc::FieldError;
use crate::models::{
    MonthItem, MonthItemCategory, MonthItemPatch, MonthStat, MonthStatPatch, NewMonthItem,
};
use crate::patch::merge_text;
use crate::service::ServiceError;
use crate::store::months::LivingExclusion;
use crate::store::{StoreError, now_timestamp};

use super::book::MonthBook;

/// Upsert a month row. Creating snapshots the live totals and the current
/// salary; explicit `null` on a total keeps it live, `recapture` re-snapshots
/// the totals plus 月初 (the live 活期 cash sum). Returns the row with its
/// derived columns.
pub async fn upsert(
    pool: &SqlitePool,
    month: chrono::NaiveDate,
    patch: &MonthStatPatch,
) -> Result<MonthStat, ServiceError> {
    let month_key = month.to_string();
    let existing = crate::store::months::load_month(pool, &month_key).await?;
    let now = now_timestamp();

    match existing {
        None => {
            // Body-supplied totals win; otherwise snapshot the live values.
            let live = crate::service::wealth::live_totals(pool).await?;
            let total_assets = patch.total_assets.unwrap_or(Some(live.total_assets));
            let liquid_assets = patch.liquid_assets.unwrap_or(Some(live.liquid_assets));
            let salary = match patch.salary {
                Some(salary) => Some(salary),
                None => crate::store::settings::Settings::load(pool).await?.salary,
            };
            let note = patch.note.as_ref().and_then(|note| note.as_deref());
            crate::store::months::insert_month(
                pool,
                &crate::store::months::MonthFields {
                    month_key: &month_key,
                    start_cash: patch.start_cash,
                    salary,
                    total_assets,
                    liquid_assets,
                    pool_input: patch.pool_input.unwrap_or(0.0),
                    end_cash_override: patch.end_cash_override.flatten(),
                    note,
                    now: &now,
                },
            )
            .await?;
        }
        Some(existing) => {
            // A present field wins over recapture, recapture wins over the
            // stored value, and `null` stores NULL (live).
            let input = if patch.recapture == Some(true) {
                Some(crate::service::wealth::totals_input(pool).await?)
            } else {
                None
            };
            let live = input.map(|input| crate::calc::live_totals(&input));
            let start_cash = patch
                .start_cash
                .or_else(|| input.map(|input| input.cash_sum))
                .or(existing.start_cash);
            let total_assets = match (patch.total_assets, live) {
                (Some(value), _) => value,
                (None, Some(live)) => Some(live.total_assets),
                (None, None) => existing.total_assets,
            };
            let liquid_assets = match (patch.liquid_assets, live) {
                (Some(value), _) => value,
                (None, Some(live)) => Some(live.liquid_assets),
                (None, None) => existing.liquid_assets,
            };
            let note = merge_text(patch.note.clone(), existing.note);
            crate::store::months::update_month(
                pool,
                &crate::store::months::MonthFields {
                    month_key: &month_key,
                    start_cash,
                    salary: patch.salary.or(existing.salary),
                    total_assets,
                    liquid_assets,
                    pool_input: patch.pool_input.unwrap_or(existing.pool_input),
                    end_cash_override: patch
                        .end_cash_override
                        .unwrap_or(existing.end_cash_override),
                    note: note.as_deref(),
                    now: &now,
                },
            )
            .await?;
        }
    }

    MonthBook::open(pool)
        .await?
        .month(&month_key)
        .ok_or_else(|| ServiceError::NotFound(format!("month {month_key} not found")))
}

/// Insert a month item: accepting a suggestion (any `auto_key`) clears its
/// dismissal tombstone in the same transaction, so it can't resurface.
/// `Err(NotFound)` while `month_key` names no month; `Err(Validation)` when
/// `exclude_from_living` rides a non-娛樂支出 item. A duplicate
/// (month, `auto_key`) hits the partial unique index → `Err(Conflict)`.
pub async fn create_item(
    pool: &SqlitePool,
    month_key: &str,
    body: &NewMonthItem,
) -> Result<MonthItem, ServiceError> {
    if crate::store::months::load_month(pool, month_key)
        .await?
        .is_none()
    {
        return Err(ServiceError::NotFound(format!(
            "month {month_key} not found"
        )));
    }
    if body.exclude_from_living && body.category != MonthItemCategory::Entertainment {
        return Err(ServiceError::Validation(vec![FieldError::new(
            "exclude_from_living",
            "exclude_from_living only applies to 娛樂支出 items",
        )]));
    }
    let label = body
        .label
        .as_deref()
        .map(str::trim)
        .filter(|label| !label.is_empty())
        .map(str::to_string);
    let auto_key = body
        .auto_key
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(str::to_string);
    let note = body
        .note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty())
        .map(str::to_string);

    let mut tx = pool.begin().await.map_err(StoreError::from)?;
    if let Some(auto_key) = &auto_key {
        crate::store::months::clear_dismissal(&mut tx, month_key, auto_key).await?;
    }
    let id = crate::store::months::insert_item(
        &mut tx,
        &crate::store::months::MonthItemFields {
            month: month_key,
            category: body.category.as_str(),
            label: label.as_deref(),
            amount: body.amount,
            exclude_from_living: body.exclude_from_living,
            auto_key: auto_key.as_deref(),
            note: note.as_deref(),
        },
    )
    .await?;
    tx.commit().await.map_err(StoreError::from)?;

    Ok(crate::store::months::item_row(pool, id).await?)
}

/// Delete a month row: its items cascade and dismissal tombstones stay.
/// `Err(NotFound)` while `month_key` names no month.
pub async fn delete_month(pool: &SqlitePool, month_key: &str) -> Result<(), ServiceError> {
    if crate::store::months::load_month(pool, month_key)
        .await?
        .is_none()
    {
        return Err(ServiceError::NotFound(format!(
            "month {month_key} not found"
        )));
    }
    crate::store::months::delete_month(pool, month_key).await?;
    Ok(())
}

/// Delete a month item. `Err(NotFound)` while `id` names no item.
pub async fn remove_item(pool: &SqlitePool, id: i64) -> Result<(), ServiceError> {
    crate::store::months::load_item(pool, id).await?;
    crate::store::months::delete_item(pool, id).await?;
    Ok(())
}

/// Tombstone a suggestion key so it stays listed flagged `dismissed`.
/// `Err(Validation)` on a blank `auto_key`.
pub async fn dismiss(
    pool: &SqlitePool,
    month_key: &str,
    auto_key: &str,
) -> Result<(), ServiceError> {
    let auto_key = auto_key.trim();
    if auto_key.is_empty() {
        return Err(ServiceError::Validation(vec![FieldError::new(
            "auto_key",
            "auto_key is required",
        )]));
    }
    crate::store::months::dismiss_item(pool, month_key, auto_key).await?;
    Ok(())
}

/// Remove a dismissal tombstone so the candidate is pending again.
/// `Err(Validation)` on a blank `auto_key`.
pub async fn undismiss(
    pool: &SqlitePool,
    month_key: &str,
    auto_key: &str,
) -> Result<(), ServiceError> {
    let auto_key = auto_key.trim();
    if auto_key.is_empty() {
        return Err(ServiceError::Validation(vec![FieldError::new(
            "auto_key",
            "auto_key is required",
        )]));
    }
    crate::store::months::undismiss_item(pool, month_key, auto_key).await?;
    Ok(())
}

/// Update a month item. The `exclude_from_living` flag is entertainment-only:
/// moving an item to another category clears it, while setting it on a
/// non-entertainment item is `Err(Validation)`.
pub async fn update_item(
    pool: &SqlitePool,
    id: i64,
    patch: &MonthItemPatch,
) -> Result<MonthItem, ServiceError> {
    let existing = crate::store::months::load_item(pool, id).await?;

    let category = patch.category.unwrap_or(existing.category);
    let label = merge_text(patch.label.clone(), existing.label);
    let amount = patch.amount.unwrap_or(existing.amount);
    let note = merge_text(patch.note.clone(), existing.note);
    if !amount.is_finite() {
        return Err(ServiceError::Validation(vec![FieldError::new(
            "amount",
            "amount must be a number",
        )]));
    }
    let exclude_from_living = match (patch.exclude_from_living, category) {
        (Some(true), MonthItemCategory::Entertainment) => true,
        (Some(true), _) => {
            return Err(ServiceError::Validation(vec![FieldError::new(
                "exclude_from_living",
                "exclude_from_living only applies to 娛樂支出 items",
            )]));
        }
        (None, MonthItemCategory::Entertainment) => existing.exclude_from_living,
        (Some(false) | None, _) => false,
    };

    crate::store::months::update_item(
        pool,
        id,
        category.as_str(),
        label.as_deref(),
        amount,
        LivingExclusion::from(exclude_from_living),
        note.as_deref(),
    )
    .await?;

    Ok(crate::store::months::item_row(pool, id).await?)
}

#[cfg(test)]
mod tests {
    use super::super::book::tests::{insert, month_key};
    use super::super::live_from;
    use super::*;

    fn empty_patch() -> MonthStatPatch {
        MonthStatPatch {
            start_cash: None,
            salary: None,
            total_assets: None,
            liquid_assets: None,
            pool_input: None,
            end_cash_override: None,
            note: None,
            recapture: None,
        }
    }

    fn item(
        category: MonthItemCategory,
        exclude: LivingExclusion,
        auto_key: Option<&str>,
    ) -> NewMonthItem {
        NewMonthItem {
            category,
            label: None,
            amount: 5.0,
            exclude_from_living: matches!(exclude, LivingExclusion::Excluded),
            auto_key: auto_key.map(str::to_string),
            note: None,
        }
    }

    #[tokio::test]
    async fn upsert_create_snapshots_the_live_totals() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        let stat = upsert(&pool, live_from(), &empty_patch())
            .await
            .expect("create");
        // Empty DB → live totals are 0.0, snapshotted as stored values.
        assert_eq!(stat.total_assets, Some(0.0));
        assert_eq!(stat.liquid_assets, Some(0.0));
    }

    #[tokio::test]
    async fn create_item_clears_the_dismissal_and_rejects_flag_on_non_entertainment() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        let first = live_from();
        insert(&pool, first, Some(1.0), Some(1.0)).await;
        let month_key = month_key(first);
        crate::store::months::dismiss_item(&pool, &month_key, "dep-start:1")
            .await
            .expect("dismiss");

        let reject = create_item(
            &pool,
            &month_key,
            &item(MonthItemCategory::Income, LivingExclusion::Excluded, None),
        )
        .await;
        assert!(matches!(reject, Err(ServiceError::Validation(_))));

        create_item(
            &pool,
            &month_key,
            &item(
                MonthItemCategory::ExtraSpend,
                LivingExclusion::Included,
                Some("dep-start:1"),
            ),
        )
        .await
        .expect("accept");
        let dismissed = crate::store::months::dismissed_keys(&pool, &month_key)
            .await
            .expect("keys");
        assert!(!dismissed.contains("dep-start:1"));
    }

    #[tokio::test]
    async fn update_item_category_change_clears_the_entertainment_flag() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        let first = live_from();
        insert(&pool, first, Some(1.0), Some(1.0)).await;
        let month_key = month_key(first);
        let item = create_item(
            &pool,
            &month_key,
            &item(
                MonthItemCategory::Entertainment,
                LivingExclusion::Excluded,
                None,
            ),
        )
        .await
        .expect("item");
        assert!(item.exclude_from_living);

        let moved = update_item(
            &pool,
            item.id,
            &MonthItemPatch {
                category: Some(MonthItemCategory::Income),
                ..Default::default()
            },
        )
        .await
        .expect("move");
        assert!(!moved.exclude_from_living);

        let flag = update_item(
            &pool,
            item.id,
            &MonthItemPatch {
                exclude_from_living: Some(true),
                ..Default::default()
            },
        )
        .await;
        assert!(matches!(flag, Err(ServiceError::Validation(_))));
    }

    /// Deleting an unstored month or item is `Err(NotFound)`; a stored one
    /// deletes.
    #[tokio::test]
    async fn delete_month_and_remove_item_report_missing_ids() {
        let pool = crate::db::connect_memory().await.expect("memory db");

        let err = delete_month(&pool, "2020-01-01")
            .await
            .expect_err("no month");
        assert_eq!(err.to_string(), "month 2020-01-01 not found");
        let err = remove_item(&pool, 7).await.expect_err("no item");
        assert_eq!(err.to_string(), "month item 7 not found");

        let first = live_from();
        insert(&pool, first, Some(1.0), Some(1.0)).await;
        let month_key = month_key(first);
        let item = create_item(
            &pool,
            &month_key,
            &item(MonthItemCategory::Income, LivingExclusion::Included, None),
        )
        .await
        .expect("item");
        remove_item(&pool, item.id).await.expect("delete item");
        delete_month(&pool, &month_key).await.expect("delete month");
    }

    /// dismiss writes the tombstone, undismiss clears it; a blank `auto_key`
    /// is a field error on both.
    #[tokio::test]
    async fn dismiss_and_undismiss_toggle_the_tombstone() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        let first = live_from();
        insert(&pool, first, Some(1.0), Some(1.0)).await;
        let month_key = month_key(first);

        for result in [
            dismiss(&pool, &month_key, "   ").await,
            undismiss(&pool, &month_key, "   ").await,
        ] {
            assert!(
                matches!(result, Err(ServiceError::Validation(fields)) if fields[0].field == "auto_key")
            );
        }

        dismiss(&pool, &month_key, "dep-start:1")
            .await
            .expect("dismiss");
        let dismissed = crate::store::months::dismissed_keys(&pool, &month_key)
            .await
            .expect("keys");
        assert!(dismissed.contains("dep-start:1"));

        undismiss(&pool, &month_key, "dep-start:1")
            .await
            .expect("undismiss");
        let dismissed = crate::store::months::dismissed_keys(&pool, &month_key)
            .await
            .expect("keys");
        assert!(!dismissed.contains("dep-start:1"));
    }
}

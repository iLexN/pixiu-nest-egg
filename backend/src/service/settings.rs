//! The `/api/settings` get/update: the scalar `app_meta` settings plus
//! the current year's pool rate, with every field's validation.

use chrono::Datelike;
use sqlx::SqlitePool;

use crate::calc::{FieldError, canonical_date};
use crate::models::{AppSettings, AppSettingsPatch, Currency, FxRateEntry, PoolRate};
use crate::service::ServiceError;
use crate::store::months::{self, DEFAULT_BILL_AMOUNT};
use crate::store::{StoreError, fx, now_timestamp, settings, today};

/// The stored settings plus the effective defaults — the same projection the
/// settings endpoint returns.
pub async fn get(pool: &SqlitePool) -> Result<AppSettings, StoreError> {
    let stored = settings::Settings::load(pool).await?;
    let pool_rate_year = today().year();
    let stored_rates = months::pool_rates(pool).await?;
    Ok(AppSettings {
        salary: stored.salary,
        pool_rate: crate::calc::pool_rate_for_year(&stored_rates, pool_rate_year),
        pool_rate_year,
        pool_rates: stored_rates
            .into_iter()
            .map(|(year, rate)| PoolRate { year, rate })
            .collect(),
        bill_amount: stored.bill_amount.unwrap_or(DEFAULT_BILL_AMOUNT),
        semi_liquid_target: stored
            .semi_liquid_target
            .unwrap_or(DEFAULT_SEMI_LIQUID_TARGET),
        money_master_start_date: stored.money_master_start_date,
        money_master_saved: stored.money_master_saved,
        money_master_target_months: stored.money_master_target_months,
        money_master_target_amount: stored.money_master_target_amount,
        money_master_month_now: stored.money_master_month_now,
        money_master_coming_save: stored.money_master_coming_save,
        goal1_amount: stored.goal1_amount,
        goal2_amount: stored.goal2_amount,
        goal3_inflation: stored.goal3_inflation.unwrap_or(DEFAULT_GOAL3_INFLATION),
        goal3_years: stored.goal3_years.unwrap_or(DEFAULT_GOAL3_YEARS),
        final_replacement: stored
            .final_replacement
            .unwrap_or(DEFAULT_FINAL_REPLACEMENT),
        goal1_target_date: stored.goal1_target_date,
        goal2_target_date: stored.goal2_target_date,
        goal3_target_date: stored.goal3_target_date,
        final_target_date: stored.final_target_date,
        calendar_private_id: stored.calendar_private_id,
    })
}

/// Apply a settings patch after validating every supplied field; `null`
/// clears a key (the effective value falls back to its default). A patch
/// carrying a 目標 field also renews the 目標最後更新 stamp.
#[expect(
    clippy::too_many_lines,
    reason = "one validated field block per setting keeps the patch in field order"
)]
pub async fn update(
    pool: &SqlitePool,
    patch: &AppSettingsPatch,
) -> Result<AppSettings, ServiceError> {
    let mut errors = Vec::new();
    if let Some(Some(salary)) = patch.salary
        && (!salary.is_finite() || salary < 0.0)
    {
        errors.push(FieldError::new("salary", "salary must not be negative"));
    }
    if let Some(Some(rate)) = patch.pool_rate
        && (!rate.is_finite() || !(0.0..1.0).contains(&rate))
    {
        errors.push(FieldError::new(
            "pool_rate",
            "pool rate is stored as a fraction (0.337 = 33.7%) and must be less than 1",
        ));
    }
    if let Some(Some(amount)) = patch.bill_amount
        && (!amount.is_finite() || amount < 0.0)
    {
        errors.push(FieldError::new(
            "bill_amount",
            "bill amount must not be negative",
        ));
    }
    if let Some(Some(ratio)) = patch.semi_liquid_target
        && (!ratio.is_finite() || !(0.0..1.0).contains(&ratio))
    {
        errors.push(FieldError::new(
            "semi_liquid_target",
            "semi-liquid target is stored as a fraction (0.25 = 25%) and must be less than 1",
        ));
    }
    if let Some(Some(date)) = &patch.money_master_start_date
        && canonical_date(date).is_none()
    {
        errors.push(FieldError::new(
            "money_master_start_date",
            "date must be YYYY-MM-DD",
        ));
    }
    for (field, value) in [
        ("money_master_month_now", patch.money_master_month_now),
        (
            "money_master_target_months",
            patch.money_master_target_months,
        ),
    ] {
        if let Some(Some(value)) = value
            && (!value.is_finite() || value <= 0.0 || value.fract() != 0.0)
        {
            errors.push(FieldError::new(field, "must be a positive whole number"));
        }
    }
    if let Some(Some(amount)) = patch.money_master_target_amount
        && (!amount.is_finite() || amount <= 0.0)
    {
        errors.push(FieldError::new(
            "money_master_target_amount",
            "must be positive",
        ));
    }
    // The bank's saved figure and coming-save are sign-free — coming save
    // legitimately goes negative while the challenge runs ahead of target.
    for (field, value) in [
        ("money_master_saved", patch.money_master_saved),
        ("money_master_coming_save", patch.money_master_coming_save),
    ] {
        if let Some(Some(value)) = value
            && !value.is_finite()
        {
            errors.push(FieldError::new(field, "must be a number"));
        }
    }
    for (field, value) in [
        ("goal1_amount", patch.goal1_amount),
        ("goal2_amount", patch.goal2_amount),
    ] {
        if let Some(Some(value)) = value
            && (!value.is_finite() || value < 0.0)
        {
            errors.push(FieldError::new(field, "goal amount must not be negative"));
        }
    }
    for (field, value) in [
        ("goal3_inflation", patch.goal3_inflation),
        ("goal3_years", patch.goal3_years),
        ("final_replacement", patch.final_replacement),
    ] {
        if let Some(Some(value)) = value
            && (!value.is_finite() || value <= 0.0)
        {
            errors.push(FieldError::new(field, "must be positive"));
        }
    }
    for (field, value) in [
        ("goal1_target_date", &patch.goal1_target_date),
        ("goal2_target_date", &patch.goal2_target_date),
        ("goal3_target_date", &patch.goal3_target_date),
        ("final_target_date", &patch.final_target_date),
    ] {
        if let Some(Some(date)) = value
            && canonical_date(date).is_none()
        {
            errors.push(FieldError::new(field, "date must be YYYY-MM-DD"));
        }
    }
    if !errors.is_empty() {
        return Err(ServiceError::Validation(errors));
    }

    let settings_patch = settings::SettingsPatch {
        salary: patch.salary,
        bill_amount: patch.bill_amount,
        semi_liquid_target: patch.semi_liquid_target,
        goal1_amount: patch.goal1_amount,
        goal2_amount: patch.goal2_amount,
        goal3_inflation: patch.goal3_inflation,
        goal3_years: patch.goal3_years,
        final_replacement: patch.final_replacement,
        goal1_target_date: patch.goal1_target_date.clone(),
        goal2_target_date: patch.goal2_target_date.clone(),
        goal3_target_date: patch.goal3_target_date.clone(),
        final_target_date: patch.final_target_date.clone(),
        money_master_start_date: patch.money_master_start_date.clone(),
        money_master_saved: patch.money_master_saved,
        money_master_target_months: patch.money_master_target_months,
        money_master_target_amount: patch.money_master_target_amount,
        money_master_month_now: patch.money_master_month_now,
        money_master_coming_save: patch.money_master_coming_save,
        // The ID is stored trimmed; a blank patch clears the key.
        calendar_private_id: patch.calendar_private_id.clone().map(|id| {
            id.and_then(|id| {
                let id = id.trim();
                (!id.is_empty()).then(|| id.to_string())
            })
        }),
        ..Default::default()
    };
    // One transaction: a patch carries several keys, and a failure midway
    // must not leave half a section stored.
    let mut tx = pool.begin().await.map_err(StoreError::from)?;
    settings_patch.apply(&mut tx).await?;
    // Every save carrying a 目標 field renews the 目標最後更新 stamp — with or
    // without a change — in the same transaction as the values it dates.
    if settings_patch.touches_goals() {
        settings::set_goals_updated_at(&mut tx, &now_timestamp()).await?;
    }
    if let Some(rate) = patch.pool_rate {
        let year = patch.pool_rate_year.unwrap_or_else(|| today().year());
        months::set_pool_rate(&mut *tx, year, rate).await?;
    }
    tx.commit().await?;
    get(pool).await.map_err(ServiceError::from)
}

/// `PATCH /api/fx-rates/{currency}`: `Some(rate)` stores it, `None` clears
/// the row so every HKD-priced total drops out of the responses. Only USD
/// exists in `fx_rates` — anything else is `Err(Validation)` on `currency`;
/// a non-finite or non-positive rate is `Err(Validation)` on `rate`.
/// Returns the stored entry, or an empty USD entry right after a clear.
pub async fn set_fx_rate(
    pool: &SqlitePool,
    currency: &str,
    rate: Option<f64>,
) -> Result<FxRateEntry, ServiceError> {
    if currency != "USD" {
        return Err(ServiceError::Validation(vec![FieldError::new(
            "currency",
            "only USD is supported",
        )]));
    }
    match rate {
        Some(rate) => {
            if !rate.is_finite() || rate <= 0.0 {
                return Err(ServiceError::Validation(vec![FieldError::new(
                    "rate",
                    "rate must be greater than 0",
                )]));
            }
            let now = now_timestamp();
            fx::set(pool, Currency::Usd, rate, &now).await?;
        }
        None => fx::clear(pool, Currency::Usd).await?,
    }
    Ok(match fx::list(pool).await?.into_iter().next() {
        Some(row) => FxRateEntry {
            currency: row.currency,
            rate_to_hkd: Some(row.rate_to_hkd),
            updated_at: Some(row.updated_at),
        },
        None => FxRateEntry {
            currency: Currency::Usd,
            rate_to_hkd: None,
            updated_at: None,
        },
    })
}

/// `goal3.inflation` / `goal3.years` / `final.replacement` — the sheet
/// literals while no `app_meta` override exists.
pub const DEFAULT_GOAL3_INFLATION: f64 = 1.07;
pub const DEFAULT_GOAL3_YEARS: f64 = 30.0;
pub const DEFAULT_FINAL_REPLACEMENT: f64 = 0.7;
/// The semi-liquid target ratio's sheet literal while no `app_meta` override
/// exists.
pub const DEFAULT_SEMI_LIQUID_TARGET: f64 = 0.25;

/// The effective 3rd-target/Final-Target constants — the sheet literals
/// (`1.07`, `30`, `0.7`) while unset.
pub fn goal_constants_of(stored: &settings::Settings) -> (f64, f64, f64) {
    (
        stored.goal3_inflation.unwrap_or(DEFAULT_GOAL3_INFLATION),
        stored.goal3_years.unwrap_or(DEFAULT_GOAL3_YEARS),
        stored
            .final_replacement
            .unwrap_or(DEFAULT_FINAL_REPLACEMENT),
    )
}

/// The effective 3rd-target/Final-Target constants — the sheet literals
/// (`1.07`, `30`, `0.7`) while unset.
pub async fn goal_constants(pool: &SqlitePool) -> Result<(f64, f64, f64), StoreError> {
    Ok(goal_constants_of(&settings::Settings::load(pool).await?))
}

/// The configured 半流動資金 target share of 流動資產 — `0.25` while unset.
pub fn semi_liquid_target_of(stored: &settings::Settings) -> f64 {
    stored
        .semi_liquid_target
        .unwrap_or(DEFAULT_SEMI_LIQUID_TARGET)
}

/// The configured 半流動資金 target share of 流動資產 — `0.25` while unset.
pub async fn semi_liquid_target(pool: &SqlitePool) -> Result<f64, StoreError> {
    Ok(semi_liquid_target_of(
        &settings::Settings::load(pool).await?,
    ))
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Non-USD currencies and non-positive/non-finite rates are field errors.
    #[tokio::test]
    async fn set_fx_rate_validates_currency_and_rate() {
        let pool = crate::db::connect_memory().await.expect("memory db");

        let err = set_fx_rate(&pool, "EUR", Some(8.0))
            .await
            .expect_err("unsupported currency");
        assert!(
            matches!(err, ServiceError::Validation(fields) if fields[0].field == "currency"
                && fields[0].message == "only USD is supported")
        );

        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let err = set_fx_rate(&pool, "USD", Some(bad))
                .await
                .expect_err("bad rate");
            assert!(
                matches!(err, ServiceError::Validation(fields) if fields[0].field == "rate"
                    && fields[0].message == "rate must be greater than 0"),
                "rate {bad} should fail"
            );
        }
    }

    /// A stored rate returns the row; a clear returns the empty USD entry.
    #[tokio::test]
    async fn set_fx_rate_stores_then_clears() {
        let pool = crate::db::connect_memory().await.expect("memory db");

        let entry = set_fx_rate(&pool, "USD", Some(7.8)).await.expect("set");
        assert_eq!(entry.currency, Currency::Usd);
        assert_eq!(entry.rate_to_hkd, Some(7.8));
        assert!(entry.updated_at.is_some());

        let cleared = set_fx_rate(&pool, "USD", None).await.expect("clear");
        assert_eq!(cleared.currency, Currency::Usd);
        assert_eq!(cleared.rate_to_hkd, None);
        assert_eq!(cleared.updated_at, None);
    }

    /// Money Master uses the same canonical date rule as the goal deadlines.
    #[tokio::test]
    async fn update_rejects_a_noncanonical_money_master_start_date() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        let err = update(
            &pool,
            &AppSettingsPatch {
                money_master_start_date: Some(Some("2023-1-1".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect_err("non-canonical date");
        assert!(
            matches!(err, ServiceError::Validation(ref fields) if fields.iter().any(|error| error.field == "money_master_start_date")),
            "got {err}"
        );
        assert_eq!(
            get(&pool).await.expect("settings").money_master_start_date,
            None
        );
    }

    /// Goal target dates must be real, canonical `YYYY-MM-DD` dates; a
    /// rejected patch writes none of its other fields either.
    #[tokio::test]
    async fn update_rejects_invalid_goal_target_dates() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        update(
            &pool,
            &AppSettingsPatch {
                goal1_amount: Some(Some(100.0)),
                ..Default::default()
            },
        )
        .await
        .expect("seed amount");

        for (field, value) in [
            ("goal1_target_date", "not-a-date"),
            ("goal2_target_date", "2027-02-29"),
            ("goal3_target_date", "2027-6-30"),
            ("final_target_date", "2045-1-1"),
        ] {
            let mut patch = AppSettingsPatch {
                goal1_amount: Some(Some(200.0)),
                ..Default::default()
            };
            match field {
                "goal1_target_date" => patch.goal1_target_date = Some(Some(value.to_string())),
                "goal2_target_date" => patch.goal2_target_date = Some(Some(value.to_string())),
                "goal3_target_date" => patch.goal3_target_date = Some(Some(value.to_string())),
                _ => patch.final_target_date = Some(Some(value.to_string())),
            }

            let err = update(&pool, &patch).await.expect_err("invalid date");
            assert!(
                matches!(err, ServiceError::Validation(fields) if fields.iter().any(|error| error.field == field)),
                "{field} should reject {value}"
            );
            let settings = get(&pool).await.expect("settings");
            assert_eq!(settings.goal1_amount, Some(100.0));
        }
    }
}

use axum::Json;
use axum::extract::State;

use super::AppState;
use crate::error::{ApiError, ErrorBody};
use crate::models::{AppSettings, AppSettingsPatch};

#[utoipa::path(
    operation_id = "settings_get",
    get,
    path = "/api/settings",
    tag = "settings",
    responses(
        (status = 200, description = "Salary and current-year pool rate", body = AppSettings),
    )
)]
pub async fn get(State(state): State<AppState>) -> Result<Json<AppSettings>, ApiError> {
    Ok(Json(crate::service::settings::get(&state.pool).await?))
}

#[utoipa::path(
    operation_id = "settings_update",
    patch,
    path = "/api/settings",
    tag = "settings",
    request_body = AppSettingsPatch,
    responses(
        (status = 200, description = "Updated settings", body = AppSettings),
        (status = 400, description = "Invalid fields", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    Json(patch): Json<AppSettingsPatch>,
) -> Result<Json<AppSettings>, ApiError> {
    Ok(Json(
        crate::service::settings::update(&state.pool, &patch).await?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connect_memory;

    #[tokio::test]
    async fn update_settings_round_trips_the_semi_liquid_target() {
        let pool = connect_memory().await.expect("memory db");
        let state = AppState { pool: pool.clone() };

        // While unset the effective ratio is the sheet's 25% literal.
        let current = get(State(state.clone())).await.expect("settings").0;
        assert_eq!(current.semi_liquid_target, 0.25);

        let updated = update(
            State(state.clone()),
            Json(AppSettingsPatch {
                semi_liquid_target: Some(Some(0.3)),
                ..Default::default()
            }),
        )
        .await
        .expect("patched")
        .0;
        assert_eq!(updated.semi_liquid_target, 0.3);
        assert_eq!(
            crate::service::settings::semi_liquid_target(&pool)
                .await
                .unwrap(),
            0.3
        );

        // `null` clears the stored value — back to the default.
        let reset = update(
            State(state.clone()),
            Json(AppSettingsPatch {
                semi_liquid_target: Some(None),
                ..Default::default()
            }),
        )
        .await
        .expect("reset")
        .0;
        assert_eq!(reset.semi_liquid_target, 0.25);

        // A share of 100%+ is meaningless for the buffer and rejected.
        let err = update(
            State(state),
            Json(AppSettingsPatch {
                semi_liquid_target: Some(Some(1.5)),
                ..Default::default()
            }),
        )
        .await
        .expect_err("rejected");
        assert!(matches!(err, ApiError::Validation(_)));
    }

    #[tokio::test]
    async fn update_settings_round_trips_the_calendar_private_id() {
        let pool = connect_memory().await.expect("memory db");
        let state = AppState { pool };

        // Unset reads as `null`.
        let current = get(State(state.clone())).await.expect("settings").0;
        assert_eq!(current.calendar_private_id, None);

        // The stored ID is trimmed.
        let updated = update(
            State(state.clone()),
            Json(AppSettingsPatch {
                calendar_private_id: Some(Some(
                    " 7a2rh1um3kbuelitfesq7aggko@group.calendar.google.com ".to_string(),
                )),
                ..Default::default()
            }),
        )
        .await
        .expect("patched")
        .0;
        assert_eq!(
            updated.calendar_private_id.as_deref(),
            Some("7a2rh1um3kbuelitfesq7aggko@group.calendar.google.com")
        );

        // A blank string clears it.
        let blanked = update(
            State(state.clone()),
            Json(AppSettingsPatch {
                calendar_private_id: Some(Some(String::new())),
                ..Default::default()
            }),
        )
        .await
        .expect("blanked")
        .0;
        assert_eq!(blanked.calendar_private_id, None);

        // So does `null`.
        let set = update(
            State(state.clone()),
            Json(AppSettingsPatch {
                calendar_private_id: Some(Some("id@group.calendar.google.com".to_string())),
                ..Default::default()
            }),
        )
        .await
        .expect("patched")
        .0;
        assert_eq!(
            set.calendar_private_id.as_deref(),
            Some("id@group.calendar.google.com")
        );
        let cleared = update(
            State(state),
            Json(AppSettingsPatch {
                calendar_private_id: Some(None),
                ..Default::default()
            }),
        )
        .await
        .expect("cleared")
        .0;
        assert_eq!(cleared.calendar_private_id, None);
    }

    #[tokio::test]
    async fn update_settings_round_trips_the_goal_settings() {
        let pool = connect_memory().await.expect("memory db");
        let state = AppState { pool };

        // The constants fall back to the sheet literals while unset.
        let current = get(State(state.clone())).await.expect("settings").0;
        assert_eq!(current.goal1_amount, None);
        assert_eq!(current.goal2_amount, None);
        assert_eq!(current.goal1_target_date, None);
        assert_eq!(current.goal2_target_date, None);
        assert_eq!(current.goal3_target_date, None);
        assert_eq!(current.final_target_date, None);
        assert_eq!(
            current.goal3_inflation,
            crate::service::settings::DEFAULT_GOAL3_INFLATION
        );
        assert_eq!(
            current.goal3_years,
            crate::service::settings::DEFAULT_GOAL3_YEARS
        );
        assert_eq!(
            current.final_replacement,
            crate::service::settings::DEFAULT_FINAL_REPLACEMENT
        );

        let updated = update(
            State(state.clone()),
            Json(AppSettingsPatch {
                goal1_amount: Some(Some(1_550_000.0)),
                goal3_inflation: Some(Some(1.05)),
                goal1_target_date: Some(Some("2027-06-30".to_string())),
                final_target_date: Some(Some("2045-12-31".to_string())),
                ..Default::default()
            }),
        )
        .await
        .expect("patched")
        .0;
        assert_eq!(updated.goal1_amount, Some(1_550_000.0));
        assert_eq!(updated.goal3_inflation, 1.05);
        assert_eq!(
            updated.goal3_years,
            crate::service::settings::DEFAULT_GOAL3_YEARS
        );
        assert_eq!(updated.goal1_target_date.as_deref(), Some("2027-06-30"));
        assert_eq!(updated.goal2_target_date, None);
        assert_eq!(updated.goal3_target_date, None);
        assert_eq!(updated.final_target_date.as_deref(), Some("2045-12-31"));

        // Past dates are valid, and an absent date field leaves the stored
        // value untouched.
        let dated = update(
            State(state.clone()),
            Json(AppSettingsPatch {
                goal3_target_date: Some(Some("2020-01-01".to_string())),
                ..Default::default()
            }),
        )
        .await
        .expect("dated")
        .0;
        assert_eq!(dated.goal1_target_date.as_deref(), Some("2027-06-30"));
        assert_eq!(dated.goal3_target_date.as_deref(), Some("2020-01-01"));
        assert_eq!(dated.final_target_date.as_deref(), Some("2045-12-31"));

        // `null` clears an amount/date and resets a constant to its default.
        let reset = update(
            State(state.clone()),
            Json(AppSettingsPatch {
                goal1_amount: Some(None),
                goal3_inflation: Some(None),
                goal1_target_date: Some(None),
                ..Default::default()
            }),
        )
        .await
        .expect("reset")
        .0;
        assert_eq!(reset.goal1_amount, None);
        assert_eq!(reset.goal1_target_date, None);
        assert_eq!(reset.goal3_target_date.as_deref(), Some("2020-01-01"));
        assert_eq!(reset.final_target_date.as_deref(), Some("2045-12-31"));
        assert_eq!(
            reset.goal3_inflation,
            crate::service::settings::DEFAULT_GOAL3_INFLATION
        );

        // Negative amounts and non-positive constants are rejected.
        for patch in [
            AppSettingsPatch {
                goal1_amount: Some(Some(-1.0)),
                ..Default::default()
            },
            AppSettingsPatch {
                goal3_years: Some(Some(0.0)),
                ..Default::default()
            },
            AppSettingsPatch {
                final_replacement: Some(Some(-0.5)),
                ..Default::default()
            },
        ] {
            let err = update(State(state.clone()), Json(patch))
                .await
                .expect_err("rejected");
            assert!(matches!(err, ApiError::Validation(_)));
        }
    }

    /// A fixed earlier save time, stored directly: "unchanged" compares
    /// against this exact string rather than against the clock.
    const EARLIER_SAVE: &str = "2026-12-23T14:05:12+08:00";

    /// Overwrite the 目標最後更新 stamp with `EARLIER_SAVE`, bypassing the patch.
    async fn seed_earlier_goals_last_saved(pool: &sqlx::SqlitePool) {
        sqlx::query(
            "INSERT INTO app_meta (key, value) VALUES ('goals.updated_at', ?) \
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        )
        .bind(EARLIER_SAVE)
        .execute(pool)
        .await
        .unwrap();
    }

    /// The 目標最後更新 stamp, as the overview echoes it.
    async fn goals_last_saved(pool: &sqlx::SqlitePool) -> Option<String> {
        crate::service::overview::build(pool)
            .await
            .expect("overview")
            .goals_last_saved
    }

    /// Send a settings patch through the handler; the response's settings.
    async fn save(state: &AppState, patch: AppSettingsPatch) -> AppSettings {
        update(State(state.clone()), Json(patch))
            .await
            .expect("patched")
            .0
    }

    /// A 目標 save records the stamp as the request's save time; an identical
    /// save renews it, and a `null` clear is a save too.
    #[tokio::test]
    async fn update_settings_records_the_goals_last_saved_stamp() {
        let pool = connect_memory().await.expect("memory db");
        let state = AppState { pool: pool.clone() };

        // No stamp before the first 目標 save.
        assert_eq!(goals_last_saved(&pool).await, None);

        // The stamp is the request's save time: a local RFC 3339 timestamp
        // with its numeric offset.
        let before = crate::store::now_timestamp();
        let saved = save(
            &state,
            AppSettingsPatch {
                goal1_amount: Some(Some(1_550_000.0)),
                ..Default::default()
            },
        )
        .await;
        let after = crate::store::now_timestamp();
        assert_eq!(saved.goal1_amount, Some(1_550_000.0));
        let stamp = goals_last_saved(&pool).await.expect("stamp recorded");
        let parse = |raw: &str| chrono::DateTime::parse_from_rfc3339(raw).expect("RFC 3339 stamp");
        assert!(
            parse(&before) <= parse(&stamp) && parse(&stamp) <= parse(&after),
            "stamp {stamp} should fall between {before} and {after}"
        );

        // An identical save — no value changes — still renews the stamp.
        seed_earlier_goals_last_saved(&pool).await;
        let again = save(
            &state,
            AppSettingsPatch {
                goal1_amount: Some(Some(1_550_000.0)),
                ..Default::default()
            },
        )
        .await;
        assert_eq!(again.goal1_amount, Some(1_550_000.0));
        let renewed = goals_last_saved(&pool).await.expect("stamp renewed");
        assert_ne!(renewed, EARLIER_SAVE);

        // Clearing a value with `null` is a save too.
        seed_earlier_goals_last_saved(&pool).await;
        let cleared = save(
            &state,
            AppSettingsPatch {
                goal1_amount: Some(None),
                ..Default::default()
            },
        )
        .await;
        assert_eq!(cleared.goal1_amount, None);
        let renewed = goals_last_saved(&pool).await.expect("stamp renewed");
        assert_ne!(renewed, EARLIER_SAVE);
    }

    /// A save carrying no 目標 field, and a rejected 目標 save, leave an
    /// existing stamp exactly as it was.
    #[tokio::test]
    async fn update_settings_leaves_the_goals_last_saved_stamp_untouched() {
        let pool = connect_memory().await.expect("memory db");
        let state = AppState { pool: pool.clone() };
        seed_earlier_goals_last_saved(&pool).await;

        // 薪金 alone is not a 目標 save.
        let paid = save(
            &state,
            AppSettingsPatch {
                salary: Some(Some(60_000.0)),
                ..Default::default()
            },
        )
        .await;
        assert_eq!(paid.salary, Some(60_000.0));
        assert_eq!(goals_last_saved(&pool).await.as_deref(), Some(EARLIER_SAVE));

        // A rejected 目標 save records nothing: neither the value nor a stamp.
        let err = update(
            State(state),
            Json(AppSettingsPatch {
                goal3_years: Some(Some(0.0)),
                ..Default::default()
            }),
        )
        .await
        .expect_err("rejected");
        assert!(matches!(err, ApiError::Validation(_)));
        assert_eq!(goals_last_saved(&pool).await.as_deref(), Some(EARLIER_SAVE));
    }
}

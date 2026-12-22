mod common;

use common::*;

#[tokio::test]
async fn deposit_receive_credits_cash_and_records_the_month_item() {
    let (app, pool) = app_with_pool().await;

    // The cash account the returned money credits into, and the month the
    // dep-end item lands in.
    let asset_id = seed_cash(&pool, "渣打", 1000.0).await;
    let (status, _) = send(
        &app,
        "PATCH",
        "/api/months/2099-10",
        Some(json!({ "start_cash": 5000 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let deposit = create_deposit(
        &app,
        json!({ "label": "SC-9632", "bank": "SC", "principal": 110_000,
                "interest": 993, "end_date": "2099-10-12" }),
    )
    .await;
    let id = deposit["id"].as_i64().expect("id");
    assert_eq!(deposit["status"], "ACTIVE");
    assert!(deposit["received_at"].is_null());

    // Before 收訖 the deposit's interest previews but does not count.
    let (_, detail) = send(&app, "GET", "/api/months/2099-10", None).await;
    approx(&detail["month"]["interest"], 0.0);
    let auto = detail["interest_auto"].as_array().expect("interest_auto");
    assert_eq!(auto.len(), 1);
    assert_eq!(auto[0]["received"], false);

    let (status, body) = send(
        &app,
        "POST",
        &format!("/api/deposits/{id}/receive"),
        Some(json!({ "account_id": asset_id, "received_at": "2099-10-12" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    assert_eq!(body["status"], "END");
    assert!(body["received_at"].is_string());

    approx(&account_amount(&pool, asset_id).await.into(), 111_993.0);
    // The exact account credited is recorded for reversal.
    let credited_account: i64 =
        sqlx::query_scalar("SELECT credited_account_id FROM deposits WHERE id = ?")
            .bind(id)
            .fetch_one(&pool)
            .await
            .expect("credited account");
    assert_eq!(credited_account, asset_id);

    let (_, detail) = send(&app, "GET", "/api/months/2099-10", None).await;
    approx(&detail["month"]["interest"], 993.0);
    let dep_end_key = format!("dep-end:{id}");
    let items = detail["items"].as_array().expect("items");
    let dep_end = items
        .iter()
        .find(|item| item["auto_key"] == dep_end_key)
        .expect("dep-end item");
    approx(&dep_end["amount"], 110_993.0);

    // Re-receiving conflicts.
    let (status, _) = send(
        &app,
        "POST",
        &format!("/api/deposits/{id}/receive"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn bond_receive_credits_principal_and_records_the_month_item() {
    let (app, pool) = app_with_pool().await;

    let asset_id = seed_cash(&pool, "HS", 500.0).await;
    let (status, _) = send(
        &app,
        "PATCH",
        "/api/months/2099-12",
        Some(json!({ "start_cash": 5000 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, bond) = send(
        &app,
        "POST",
        "/api/bonds",
        Some(json!({ "label": "silver bond", "principal": 100_000,
                     "maturity_date": "2099-12-23" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {bond}");
    let id = bond["id"].as_i64().expect("id");
    assert!(bond["received_at"].is_null());

    // 收訖 the principal return: credit the cash row, record the bond-end item.
    let (status, body) = send(
        &app,
        "POST",
        &format!("/api/bonds/{id}/receive"),
        Some(json!({ "account_id": asset_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    assert!(body["received_at"].is_string());

    approx(&account_amount(&pool, asset_id).await.into(), 100_500.0);
    let bond_end_key = format!("bond-end:{id}");
    let (_, detail) = send(&app, "GET", "/api/months/2099-12", None).await;
    let item = detail["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|item| item["auto_key"] == bond_end_key)
        .expect("bond-end item");
    approx(&item["amount"], 100_000.0);
}

// --- 4.7 dividends (派息) ---

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "the test walks one scenario end to end"
)]
async fn coupon_and_dividend_receive_banks_in_and_records_the_item() {
    let (app, pool) = app_with_pool().await;

    // HS cash account + month rows for the receipts' months.
    let hs_id = seed_cash(&pool, "HS", 100.0).await;
    for ym in ["2099-10", "2099-11"] {
        send(
            &app,
            "PATCH",
            &format!("/api/months/{ym}"),
            Some(json!({ "start_cash": 1.0 })),
        )
        .await;
    }

    // --- coupon: 收訖 banks into HS and stores the coupon:<id> item ---
    let (status, bond) = send(
        &app,
        "POST",
        "/api/bonds",
        Some(json!({ "label": "silver bond", "principal": 100_000,
                     "maturity_date": "2099-12-23" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {bond}");
    let bond_id = bond["id"].as_i64().expect("bond id");
    let (status, coupon) = send(
        &app,
        "POST",
        "/api/coupons",
        Some(json!({ "bond_id": bond_id, "pay_date": "2099-10-23",
                     "per_10k": 200.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {coupon}");
    let coupon_id = coupon["id"].as_i64().expect("coupon id");

    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/coupons/{coupon_id}"),
        Some(json!({ "received_amount": 1000.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");

    approx(&account_amount(&pool, hs_id).await.into(), 1100.0);
    let coupon_key = format!("coupon:{coupon_id}");
    let (_, detail) = send(&app, "GET", "/api/months/2099-10", None).await;
    let item = detail["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|i| i["auto_key"] == coupon_key)
        .expect("coupon item");
    approx(&item["amount"], 1000.0);

    // Clearing received_amount reverses the credit and drops the item.
    let (status, _) = send(
        &app,
        "PATCH",
        &format!("/api/coupons/{coupon_id}"),
        Some(json!({ "received_amount": null })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    approx(&account_amount(&pool, hs_id).await.into(), 100.0);
    let (_, detail) = send(&app, "GET", "/api/months/2099-10", None).await;
    assert!(
        detail["items"]
            .as_array()
            .expect("items")
            .iter()
            .all(|i| i["auto_key"] != coupon_key)
    );

    // --- HK dividend: 收訖 banks into HS + div:<id> item ---
    let stock = create_stock(&app, "HK", "中國銀行", None).await;
    create_buy(&app, stock, "2099-10-01", 1000.0, 5000.0).await;
    let (status, div) = send(
        &app,
        "POST",
        "/api/dividends",
        Some(json!({ "market": "HK", "code": "中國銀行",
                     "pay_date": "2099-11-05", "estimated_amount": 480.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {div}");
    let div_id = div["id"].as_i64().expect("div id");

    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/dividends/{div_id}"),
        Some(json!({ "received_amount": 500.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    approx(&account_amount(&pool, hs_id).await.into(), 600.0);
    let div_key = format!("div:{div_id}");
    let (_, detail) = send(&app, "GET", "/api/months/2099-11", None).await;
    assert!(
        detail["items"]
            .as_array()
            .expect("items")
            .iter()
            .any(|i| i["auto_key"] == div_key)
    );

    // --- US dividend: 收訖 banks into IBKR USD cash, no month item ---
    create_stock(&app, "US", "AAPL", None).await;
    let (status, div) = send(
        &app,
        "POST",
        "/api/dividends",
        Some(json!({ "market": "US", "code": "AAPL",
                     "pay_date": "2099-11-10", "estimated_amount": 200.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {div}");
    let us_id = div["id"].as_i64().expect("us div id");
    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/dividends/{us_id}"),
        Some(json!({ "received_amount": 200.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    approx(&account_amount(&pool, hs_id).await.into(), 600.0); // HS untouched
    let (_, overview) = send(&app, "GET", "/api/overview", None).await;
    approx(&overview["ibkr"]["usd_cash"], 200.0);
    // The recorded credit points at the IBKR USD broker account.
    let ibkr_usd: i64 = sqlx::query_scalar(
        "SELECT id FROM cash_accounts WHERE role = 'broker' AND currency = 'USD'",
    )
    .fetch_one(&pool)
    .await
    .expect("IBKR USD account");
    let credited_account: i64 =
        sqlx::query_scalar("SELECT credited_account_id FROM dividends WHERE id = ?")
            .bind(us_id)
            .fetch_one(&pool)
            .await
            .expect("credited account");
    assert_eq!(credited_account, ibkr_usd);
    let (_, detail) = send(&app, "GET", "/api/months/2099-11", None).await;
    assert!(
        detail["items"]
            .as_array()
            .expect("items")
            .iter()
            .all(|i| i["auto_key"] != format!("div:{us_id}"))
    );

    // Un-receipt returns the IBKR cash.
    let (status, _) = send(
        &app,
        "PATCH",
        &format!("/api/dividends/{us_id}"),
        Some(json!({ "received_amount": null })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, overview) = send(&app, "GET", "/api/overview", None).await;
    approx(&overview["ibkr"]["usd_cash"], 0.0);
}

/// A coupon receipt banks into the default account; after the default moves,
/// clearing the receipt reverses the ORIGINAL account, not the new default.
#[tokio::test]
async fn coupon_reversal_follows_the_recorded_account_after_default_moves() {
    let (app, pool) = app_with_pool().await;

    let hs_id = seed_cash(&pool, "HS", 100.0).await;
    let sc_id = seed_cash(&pool, "渣打", 0.0).await;
    send(
        &app,
        "PATCH",
        "/api/months/2099-10",
        Some(json!({ "start_cash": 1.0 })),
    )
    .await;

    let (status, bond) = send(
        &app,
        "POST",
        "/api/bonds",
        Some(json!({ "label": "b", "principal": 100_000, "maturity_date": "2099-12-23" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {bond}");
    let bond_id = bond["id"].as_i64().expect("bond id");
    let (status, coupon) = send(
        &app,
        "POST",
        "/api/coupons",
        Some(json!({ "bond_id": bond_id, "pay_date": "2099-10-23", "per_10k": 200.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {coupon}");
    let coupon_id = coupon["id"].as_i64().expect("coupon id");

    // 收訖 into the HS default.
    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/coupons/{coupon_id}"),
        Some(json!({ "received_amount": 1000.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    approx(&account_amount(&pool, hs_id).await.into(), 1100.0);
    let credited_account: i64 =
        sqlx::query_scalar("SELECT credited_account_id FROM bond_coupons WHERE id = ?")
            .bind(coupon_id)
            .fetch_one(&pool)
            .await
            .expect("credited account");
    assert_eq!(credited_account, hs_id);

    // Move the default to 渣打.
    sqlx::query("UPDATE cash_accounts SET is_default_receipt = 0 WHERE id = ?")
        .bind(hs_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE cash_accounts SET is_default_receipt = 1 WHERE id = ?")
        .bind(sc_id)
        .execute(&pool)
        .await
        .unwrap();

    // Clearing the receipt subtracts from HS — the recorded account.
    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/coupons/{coupon_id}"),
        Some(json!({ "received_amount": null })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    approx(&account_amount(&pool, hs_id).await.into(), 100.0);
    approx(&account_amount(&pool, sc_id).await.into(), 0.0);
}

// --- 5.1 fx rates ---

#[tokio::test]
async fn deposit_receive_rejects_a_wrong_currency_account() {
    let (app, pool) = app_with_pool().await;

    let usd_broker: i64 = sqlx::query_scalar(
        "SELECT id FROM cash_accounts WHERE role = 'broker' AND currency = 'USD'",
    )
    .fetch_one(&pool)
    .await
    .expect("IBKR USD account");

    let deposit = create_deposit(
        &app,
        json!({ "label": "SC-9632", "bank": "SC", "principal": 110_000,
                "interest": 993, "end_date": "2099-10-12" }),
    )
    .await;
    let id = deposit["id"].as_i64().expect("id");

    let (status, body) = send(
        &app,
        "POST",
        &format!("/api/deposits/{id}/receive"),
        Some(json!({ "account_id": usd_broker })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body = {body}");
    assert_eq!(body["fields"][0]["field"], "account_id");
}

#[tokio::test]
async fn deposit_receive_without_bank_in_changes_no_account() {
    let (app, pool) = app_with_pool().await;

    let hs_id = seed_cash(&pool, "HS", 1000.0).await;
    let deposit = create_deposit(
        &app,
        json!({ "label": "SC-9632", "bank": "SC", "principal": 110_000,
                "interest": 993, "end_date": "2099-10-12" }),
    )
    .await;
    let id = deposit["id"].as_i64().expect("id");

    let (status, body) = send(
        &app,
        "POST",
        &format!("/api/deposits/{id}/receive"),
        Some(json!({ "bank_in": false, "received_at": "2099-10-12" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    assert!(body["credited_account_id"].is_null());
    // On-time 收訖: end_date and note1 stay untouched.
    assert_eq!(body["end_date"], "2099-10-12");
    assert!(body["note1"].is_null());
    approx(&account_amount(&pool, hs_id).await.into(), 1000.0);
}

#[tokio::test]
async fn hk_dividend_receive_into_a_chosen_account_credits_it() {
    let (app, pool) = app_with_pool().await;

    seed_cash(&pool, "HS", 100.0).await;
    let sc_id = seed_cash(&pool, "渣打", 500.0).await;

    create_stock(&app, "HK", "中國銀行", None).await;
    let (status, div) = send(
        &app,
        "POST",
        "/api/dividends",
        Some(json!({ "market": "HK", "code": "中國銀行",
                     "pay_date": "2099-11-05", "estimated_amount": 480.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {div}");
    let div_id = div["id"].as_i64().expect("div id");

    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/dividends/{div_id}"),
        Some(json!({ "received_amount": 500.0, "account_id": sc_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    assert_eq!(body["credited_account_id"], sc_id);
    approx(&body["credited_amount"], 500.0);
    approx(&account_amount(&pool, sc_id).await.into(), 1000.0);
}

// --- delete reverses the receipt ---

#[tokio::test]
async fn dividend_delete_reverses_the_credit_and_retires_the_item() {
    let (app, pool) = app_with_pool().await;

    let hs_id = seed_cash(&pool, "HS", 100.0).await;
    let (status, _) = send(
        &app,
        "PATCH",
        "/api/months/2099-11",
        Some(json!({ "start_cash": 1.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    create_stock(&app, "HK", "中國銀行", None).await;
    let (status, div) = send(
        &app,
        "POST",
        "/api/dividends",
        Some(json!({ "market": "HK", "code": "中國銀行",
                     "pay_date": "2099-11-05", "estimated_amount": 480.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {div}");
    let div_id = div["id"].as_i64().expect("div id");
    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/dividends/{div_id}"),
        Some(json!({ "received_amount": 500.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    approx(&account_amount(&pool, hs_id).await.into(), 600.0);
    let div_key = format!("div:{div_id}");
    let (_, detail) = send(&app, "GET", "/api/months/2099-11", None).await;
    assert!(
        detail["items"]
            .as_array()
            .expect("items")
            .iter()
            .any(|i| i["auto_key"] == div_key)
    );

    let (status, _) = send(&app, "DELETE", &format!("/api/dividends/{div_id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    approx(&account_amount(&pool, hs_id).await.into(), 100.0);
    let (_, detail) = send(&app, "GET", "/api/months/2099-11", None).await;
    assert!(
        detail["items"]
            .as_array()
            .expect("items")
            .iter()
            .all(|i| i["auto_key"] != div_key)
    );

    // The row is gone; a second delete is a 404.
    let (status, _) = send(&app, "DELETE", &format!("/api/dividends/{div_id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn coupon_delete_reverses_the_credit_and_retires_the_item() {
    let (app, pool) = app_with_pool().await;

    let hs_id = seed_cash(&pool, "HS", 100.0).await;
    let (status, _) = send(
        &app,
        "PATCH",
        "/api/months/2099-10",
        Some(json!({ "start_cash": 1.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, bond) = send(
        &app,
        "POST",
        "/api/bonds",
        Some(json!({ "label": "silver bond", "principal": 100_000,
                     "maturity_date": "2099-12-23" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {bond}");
    let bond_id = bond["id"].as_i64().expect("bond id");
    let (status, coupon) = send(
        &app,
        "POST",
        "/api/coupons",
        Some(json!({ "bond_id": bond_id, "pay_date": "2099-10-23",
                     "per_10k": 200.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {coupon}");
    let coupon_id = coupon["id"].as_i64().expect("coupon id");

    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/coupons/{coupon_id}"),
        Some(json!({ "received_amount": 1000.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    approx(&account_amount(&pool, hs_id).await.into(), 1100.0);
    let coupon_key = format!("coupon:{coupon_id}");
    let (_, detail) = send(&app, "GET", "/api/months/2099-10", None).await;
    assert!(
        detail["items"]
            .as_array()
            .expect("items")
            .iter()
            .any(|i| i["auto_key"] == coupon_key)
    );

    let (status, _) = send(&app, "DELETE", &format!("/api/coupons/{coupon_id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    approx(&account_amount(&pool, hs_id).await.into(), 100.0);
    let (_, detail) = send(&app, "GET", "/api/months/2099-10", None).await;
    assert!(
        detail["items"]
            .as_array()
            .expect("items")
            .iter()
            .all(|i| i["auto_key"] != coupon_key)
    );

    let (status, _) = send(&app, "DELETE", &format!("/api/coupons/{coupon_id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn bond_delete_reverses_every_credit_and_retires_every_item() {
    let (app, pool) = app_with_pool().await;

    let hs_id = seed_cash(&pool, "HS", 100.0).await;
    for ym in ["2099-10", "2099-12"] {
        let (status, _) = send(
            &app,
            "PATCH",
            &format!("/api/months/{ym}"),
            Some(json!({ "start_cash": 1.0 })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    let (status, bond) = send(
        &app,
        "POST",
        "/api/bonds",
        Some(json!({ "label": "silver bond", "principal": 100_000,
                     "maturity_date": "2099-12-23" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {bond}");
    let bond_id = bond["id"].as_i64().expect("bond id");
    let (status, coupon) = send(
        &app,
        "POST",
        "/api/coupons",
        Some(json!({ "bond_id": bond_id, "pay_date": "2099-10-23",
                     "per_10k": 200.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {coupon}");
    let coupon_id = coupon["id"].as_i64().expect("coupon id");

    // 收訖 the coupon and the principal return: 101000 into HS.
    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/coupons/{coupon_id}"),
        Some(json!({ "received_amount": 1000.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    let (status, body) = send(
        &app,
        "POST",
        &format!("/api/bonds/{bond_id}/receive"),
        Some(json!({ "account_id": hs_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    approx(&account_amount(&pool, hs_id).await.into(), 101_100.0);
    let bond_end_key = format!("bond-end:{bond_id}");
    let coupon_key = format!("coupon:{coupon_id}");
    let (_, detail) = send(&app, "GET", "/api/months/2099-12", None).await;
    assert!(
        detail["items"]
            .as_array()
            .expect("items")
            .iter()
            .any(|i| i["auto_key"] == bond_end_key)
    );

    let (status, _) = send(&app, "DELETE", &format!("/api/bonds/{bond_id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    approx(&account_amount(&pool, hs_id).await.into(), 100.0);
    for (ym, key) in [("2099-10", &coupon_key), ("2099-12", &bond_end_key)] {
        let (_, detail) = send(&app, "GET", &format!("/api/months/{ym}"), None).await;
        assert!(
            detail["items"]
                .as_array()
                .expect("items")
                .iter()
                .all(|i| i["auto_key"] != *key)
        );
    }
    let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM bond_coupons WHERE bond_id = ?")
        .bind(bond_id)
        .fetch_one(&pool)
        .await
        .expect("coupons");
    assert_eq!(remaining, 0);

    let (status, _) = send(&app, "DELETE", &format!("/api/bonds/{bond_id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

// --- 5.1 settings move ---

/// A direct amount edit on an already-received coupon or dividend is a 400
/// naming `received_amount`, and the credit and month item stay as recorded.
#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "the test walks the coupon and dividend scenarios end to end"
)]
async fn editing_the_amount_of_a_received_receipt_is_rejected() {
    let (app, pool) = app_with_pool().await;
    let hs_id = seed_cash(&pool, "HS", 0.0).await;
    for month in ["2099-10", "2099-11"] {
        let (status, _) = send(
            &app,
            "PATCH",
            &format!("/api/months/{month}"),
            Some(json!({ "start_cash": 0 })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    // --- coupon ---
    let (status, bond) = send(
        &app,
        "POST",
        "/api/bonds",
        Some(json!({ "label": "silver bond", "principal": 100_000,
                     "maturity_date": "2099-12-23" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {bond}");
    let bond_id = bond["id"].as_i64().expect("bond id");
    let (status, coupon) = send(
        &app,
        "POST",
        "/api/coupons",
        Some(json!({ "bond_id": bond_id, "pay_date": "2099-10-23",
                     "per_10k": 200.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {coupon}");
    let coupon_id = coupon["id"].as_i64().expect("coupon id");
    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/coupons/{coupon_id}"),
        Some(json!({ "received_amount": 1000.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");

    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/coupons/{coupon_id}"),
        Some(json!({ "received_amount": 1200.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body = {body}");
    assert!(
        body["fields"]
            .as_array()
            .expect("fields")
            .iter()
            .any(|f| f["field"] == "received_amount"),
        "body = {body}"
    );
    approx(&account_amount(&pool, hs_id).await.into(), 1000.0);
    let (_, detail) = send(&app, "GET", "/api/months/2099-10", None).await;
    let coupon_key = format!("coupon:{coupon_id}");
    let item = detail["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|i| i["auto_key"] == coupon_key)
        .expect("coupon item still recorded");
    approx(&item["amount"], 1000.0);
    let coupon_amount: Option<f64> =
        sqlx::query_scalar("SELECT received_amount FROM bond_coupons WHERE id = ?")
            .bind(coupon_id)
            .fetch_one(&pool)
            .await
            .expect("coupon row");
    assert_eq!(coupon_amount, Some(1000.0));

    // --- dividend ---
    let stock = create_stock(&app, "HK", "中國銀行", None).await;
    create_buy(&app, stock, "2099-10-01", 1000.0, 5000.0).await;
    let (status, div) = send(
        &app,
        "POST",
        "/api/dividends",
        Some(json!({ "market": "HK", "code": "中國銀行",
                     "pay_date": "2099-11-05", "estimated_amount": 480.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {div}");
    let div_id = div["id"].as_i64().expect("div id");
    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/dividends/{div_id}"),
        Some(json!({ "received_amount": 500.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");

    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/dividends/{div_id}"),
        Some(json!({ "received_amount": 550.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body = {body}");
    assert!(
        body["fields"]
            .as_array()
            .expect("fields")
            .iter()
            .any(|f| f["field"] == "received_amount"),
        "body = {body}"
    );
    approx(&account_amount(&pool, hs_id).await.into(), 1500.0);
    let dividend_amount: Option<f64> =
        sqlx::query_scalar("SELECT received_amount FROM dividends WHERE id = ?")
            .bind(div_id)
            .fetch_one(&pool)
            .await
            .expect("dividend row");
    assert_eq!(dividend_amount, Some(500.0));
}

// --- sign validation + race-guard surface tests (2026-12-22-audit-hardening) ---

#[tokio::test]
async fn deposit_receive_rejects_negative_interest_and_writes_nothing() {
    let (app, pool) = app_with_pool().await;
    let asset_id = seed_cash(&pool, "渣打", 1000.0).await;
    send(
        &app,
        "PATCH",
        "/api/months/2099-10",
        Some(json!({ "start_cash": 5000 })),
    )
    .await;
    let deposit = create_deposit(
        &app,
        json!({ "label": "SC-9632", "bank": "SC", "principal": 110_000,
                "interest": 993, "end_date": "2099-10-12" }),
    )
    .await;
    let id = deposit["id"].as_i64().expect("id");

    // A sign slip would subtract 993 from the account instead of adding —
    // the request must fail before anything moves.
    let (status, body) = send(
        &app,
        "POST",
        &format!("/api/deposits/{id}/receive"),
        Some(json!({ "account_id": asset_id, "received_at": "2099-10-12", "interest": -993.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body = {body}");

    approx(&account_amount(&pool, asset_id).await.into(), 1000.0);
    let (_, stored) = send(&app, "GET", "/api/deposits?status=active", None).await;
    assert!(stored.as_array().expect("deposits")[0]["received_at"].is_null());
    let (_, detail) = send(&app, "GET", "/api/months/2099-10", None).await;
    assert!(
        detail["items"]
            .as_array()
            .expect("items")
            .iter()
            .all(|i| i["auto_key"] != format!("dep-end:{id}"))
    );
}

#[tokio::test]
async fn bond_receive_rejects_a_negative_credit_amount_and_writes_nothing() {
    let (app, pool) = app_with_pool().await;
    let asset_id = seed_cash(&pool, "HS", 500.0).await;
    send(
        &app,
        "PATCH",
        "/api/months/2099-12",
        Some(json!({ "start_cash": 5000 })),
    )
    .await;
    let (status, bond) = send(
        &app,
        "POST",
        "/api/bonds",
        Some(json!({ "label": "silver bond", "principal": 100_000,
                     "maturity_date": "2099-12-23" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {bond}");
    let id = bond["id"].as_i64().expect("id");

    // The typo case from the audit: -99500 would drain the account.
    let (status, body) = send(
        &app,
        "POST",
        &format!("/api/bonds/{id}/receive"),
        Some(json!({ "account_id": asset_id, "received_at": "2099-12-23",
                     "credit_amount": -99_500.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body = {body}");

    approx(&account_amount(&pool, asset_id).await.into(), 500.0);
    let (_, stored) = send(&app, "GET", &format!("/api/bonds/{id}"), None).await;
    assert!(stored["received_at"].is_null());
    let (_, detail) = send(&app, "GET", "/api/months/2099-12", None).await;
    assert!(
        detail["items"]
            .as_array()
            .expect("items")
            .iter()
            .all(|i| i["auto_key"] != format!("bond-end:{id}"))
    );
}

#[tokio::test]
async fn deposit_re_receive_conflicts_without_moving_money() {
    let (app, pool) = app_with_pool().await;
    let asset_id = seed_cash(&pool, "渣打", 1000.0).await;
    send(
        &app,
        "PATCH",
        "/api/months/2099-10",
        Some(json!({ "start_cash": 5000 })),
    )
    .await;
    let deposit = create_deposit(
        &app,
        json!({ "label": "SC-9632", "bank": "SC", "principal": 110_000,
                "interest": 993, "end_date": "2099-10-12" }),
    )
    .await;
    let id = deposit["id"].as_i64().expect("id");

    let (status, body) = send(
        &app,
        "POST",
        &format!("/api/deposits/{id}/receive"),
        Some(json!({ "account_id": asset_id, "received_at": "2099-10-12" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    approx(&account_amount(&pool, asset_id).await.into(), 111_993.0);

    let (status, _) = send(
        &app,
        "POST",
        &format!("/api/deposits/{id}/receive"),
        Some(json!({ "account_id": asset_id, "received_at": "2099-10-12" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    // The rejected retry moves nothing: the account keeps the single credit.
    approx(&account_amount(&pool, asset_id).await.into(), 111_993.0);
}

#[tokio::test]
async fn dividend_receive_resubmission_credits_nothing_twice() {
    let (app, pool) = app_with_pool().await;
    let hs_id = seed_cash(&pool, "HS", 100.0).await;
    send(
        &app,
        "PATCH",
        "/api/months/2099-11",
        Some(json!({ "start_cash": 1.0 })),
    )
    .await;
    let stock = create_stock(&app, "HK", "中國銀行", None).await;
    create_buy(&app, stock, "2099-10-01", 1000.0, 5000.0).await;
    let (status, div) = send(
        &app,
        "POST",
        "/api/dividends",
        Some(json!({ "market": "HK", "code": "中國銀行",
                     "pay_date": "2099-11-05", "estimated_amount": 480.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {div}");
    let div_id = div["id"].as_i64().expect("div id");

    for _ in 0..2 {
        let (status, body) = send(
            &app,
            "PATCH",
            &format!("/api/dividends/{div_id}"),
            Some(json!({ "received_amount": 500.0, "account_id": hs_id })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "body = {body}");
    }
    // A bit-identical resubmission is a legal no-op: one credit, not two.
    approx(&account_amount(&pool, hs_id).await.into(), 600.0);
}

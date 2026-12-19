mod common;

use common::*;

#[tokio::test]
async fn cash_account_crud_and_rules() {
    let app = app().await;

    let (status, body) = send(
        &app,
        "POST",
        "/api/cash-accounts",
        Some(json!({ "label": "HS", "currency": "HKD", "role": "bank",
                     "amount": 100.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {body}");
    let hs_id = body["id"].as_i64().expect("id");
    assert_eq!(body["currency"], "HKD");
    assert_eq!(body["role"], "bank");

    // A USD bank is meaningless.
    let (status, body) = send(
        &app,
        "POST",
        "/api/cash-accounts",
        Some(json!({ "label": "USD bank", "currency": "USD", "role": "bank" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body = {body}");
    assert_eq!(body["fields"][0]["field"], "currency");

    // The migration seeds one USD broker (IBKR USD); a second conflicts.
    let (status, _) = send(
        &app,
        "POST",
        "/api/cash-accounts",
        Some(json!({ "label": "other USD broker", "currency": "USD",
                     "role": "broker" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // Broker accounts cannot be deleted.
    let (status, body) = send(&app, "GET", "/api/cash-accounts", None).await;
    assert_eq!(status, StatusCode::OK);
    let broker_id = body
        .as_array()
        .expect("accounts")
        .iter()
        .find(|a| a["role"] == "broker")
        .expect("a broker account")["id"]
        .as_i64()
        .expect("broker id");
    let (status, _) = send(
        &app,
        "DELETE",
        &format!("/api/cash-accounts/{broker_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // Flagging 渣打 as the HKD default unflags HS in the same transaction.
    let (status, body) = send(
        &app,
        "POST",
        "/api/cash-accounts",
        Some(json!({ "label": "渣打", "currency": "HKD", "role": "bank" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {body}");
    let sc_id = body["id"].as_i64().expect("id");

    let (status, _) = send(
        &app,
        "PATCH",
        &format!("/api/cash-accounts/{hs_id}"),
        Some(json!({ "is_default_receipt": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = send(
        &app,
        "PATCH",
        &format!("/api/cash-accounts/{sc_id}"),
        Some(json!({ "is_default_receipt": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    assert_eq!(body["is_default_receipt"], true);

    let (status, body) = send(&app, "GET", "/api/cash-accounts", None).await;
    assert_eq!(status, StatusCode::OK);
    let accounts = body.as_array().expect("accounts");
    let hs = accounts.iter().find(|a| a["id"] == hs_id).expect("HS");
    assert_eq!(hs["is_default_receipt"], false);
}

#[tokio::test]
async fn cash_move_between_banks() {
    let app = app().await;
    let mut ids = Vec::new();
    for (label, amount) in [("HS", 30000.0), ("渣打", 1549.01)] {
        let (status, body) = send(
            &app,
            "POST",
            "/api/cash-accounts",
            Some(json!({ "label": label, "currency": "HKD", "role": "bank",
                         "amount": amount })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "body = {body}");
        ids.push(body["id"].as_i64().expect("id"));
    }
    let (hs, sc) = (ids[0], ids[1]);

    let (status, body) = send(
        &app,
        "POST",
        "/api/cash-accounts/moves",
        Some(json!({ "from_account_id": hs, "to_account_id": sc, "amount": 10000.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    assert_eq!(body[0]["id"], hs);
    approx(&body[0]["amount"], 20000.0);
    assert_eq!(body[1]["id"], sc);
    approx(&body[1]["amount"], 11549.01);

    let (status, body) = send(
        &app,
        "POST",
        "/api/cash-accounts/moves",
        Some(json!({ "from_account_id": hs, "to_account_id": sc, "amount": 999_999.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body = {body}");
    assert_eq!(body["fields"][0]["field"], "amount");

    let (status, body) = send(
        &app,
        "POST",
        "/api/cash-accounts/moves",
        Some(json!({ "from_account_id": hs, "to_account_id": 9999, "amount": 1.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "body = {body}");
    assert_eq!(body["error"], "not_found");

    // Neither rejected move touched the source.
    let (status, body) = send(&app, "GET", "/api/cash-accounts", None).await;
    assert_eq!(status, StatusCode::OK);
    let hs_row = body
        .as_array()
        .expect("accounts")
        .iter()
        .find(|a| a["id"] == hs)
        .expect("HS");
    approx(&hs_row["amount"], 20000.0);
}

#[tokio::test]
async fn cash_move_with_a_card() {
    let app = app().await;

    let (status, body) = send(
        &app,
        "POST",
        "/api/cash-accounts",
        Some(json!({ "label": "HS", "currency": "HKD", "role": "bank",
                     "amount": 30000.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {body}");
    let hs = body["id"].as_i64().expect("id");

    let (status, body) = send(
        &app,
        "POST",
        "/api/cash-accounts",
        Some(
            json!({ "label": "信用卡", "currency": "HKD", "role": "card",
                     "amount": -12000.0 }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {body}");
    let card = body["id"].as_i64().expect("id");

    // A move to a card pays the debt down.
    let (status, body) = send(
        &app,
        "POST",
        "/api/cash-accounts/moves",
        Some(json!({ "from_account_id": hs, "to_account_id": card, "amount": 12000.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
    assert_eq!(body[0]["id"], hs);
    approx(&body[0]["amount"], 18000.0);
    assert_eq!(body[1]["id"], card);
    approx(&body[1]["amount"], 0.0);

    // A card is never a move source.
    let (status, body) = send(
        &app,
        "POST",
        "/api/cash-accounts/moves",
        Some(json!({ "from_account_id": card, "to_account_id": hs, "amount": 1.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body = {body}");
    assert_eq!(body["fields"][0]["field"], "from_account_id");

    // The HKD broker is not a move destination either.
    let (status, body) = send(&app, "GET", "/api/cash-accounts", None).await;
    assert_eq!(status, StatusCode::OK);
    let broker = body
        .as_array()
        .expect("accounts")
        .iter()
        .find(|a| a["role"] == "broker" && a["currency"] == "HKD")
        .expect("HKD broker")["id"]
        .as_i64()
        .expect("broker id");
    let (status, body) = send(
        &app,
        "POST",
        "/api/cash-accounts/moves",
        Some(json!({ "from_account_id": hs, "to_account_id": broker, "amount": 1.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body = {body}");
    assert_eq!(body["fields"][0]["field"], "to_account_id");

    // Neither rejected move touched the source.
    let (status, body) = send(&app, "GET", "/api/cash-accounts", None).await;
    assert_eq!(status, StatusCode::OK);
    let hs_row = body
        .as_array()
        .expect("accounts")
        .iter()
        .find(|a| a["id"] == hs)
        .expect("HS");
    approx(&hs_row["amount"], 18000.0);
}

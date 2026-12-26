//! Tests that an item sent to one investigator's phone reaches that phone and no other. They
//! drive the real routes in process against a database, and are skipped without `DATABASE_URL`.
//!
//! APIs:
//! - `a_private_item_reaches_one_phone_only`: a text and a picture, sent and cleared
//! - `a_private_send_to_another_campaign_is_refused`: the investigator must sit at the table

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::Router;
use coc_phoenix::content::starter_pack_file;
use coc_phoenix::{db, routes, AppState};
use serde_json::{json, Value};
use tower::ServiceExt;

/// Description: The Keeper's key these tests use.
const KEY: &str = "test-keeper-key";

/// Description: The text that only the first phone may ever hold.
const SECRET: &str = "Only you hear the scratching under unit nine.";

#[tokio::test]
async fn a_private_item_reaches_one_phone_only() {
    let Some(app) = boot().await else { return };
    let (campaign, code) = new_campaign(&app).await;
    let first = seat(&app, &code, "Mara Quill").await;
    let second = seat(&app, &code, "Tobias Fenn").await;
    let show = format!("/table/campaigns/{campaign}/show");

    ok(&app, "POST", &show, json!({ "kind": "text", "text": "Everyone sees the gate." })).await;
    let sent = json!({ "kind": "text", "text": SECRET, "investigatorId": first });
    let reply = ok(&app, "POST", &show, sent).await;
    assert_eq!(reply["privateShownSeq"], 1);

    let mine = ok(&app, "GET", &format!("/table/play/{first}"), Value::Null).await;
    assert_eq!(
        mine["privateShown"],
        json!({ "kind": "text", "title": "", "text": SECRET, "private": true })
    );
    assert_eq!(mine["shown"]["text"], "Everyone sees the gate.");
    assert_eq!(mine["shownSeq"], 1);
    phone_holds_nothing_of(&app, &second, &code, &[SECRET]).await;

    let slot = format!("/table/campaigns/{campaign}/pictures/location/hidden-door/file");
    let filed = call(&app, "PUT", &slot, "image/png", Body::from("not a real picture")).await;
    assert_eq!(filed.0, StatusCode::OK);
    let picture: Value = serde_json::from_str(&filed.1).unwrap();
    let picture = picture["id"].as_str().unwrap();
    let sent = json!({ "kind": "picture", "pictureId": picture, "investigatorId": first });
    ok(&app, "POST", &show, sent).await;
    let mine = ok(&app, "GET", &format!("/table/play/{first}"), Value::Null).await;
    assert_eq!(mine["privateShown"]["pictureId"], picture);
    assert_eq!(mine["privateShownSeq"], 2);
    phone_holds_nothing_of(&app, &second, &code, &[picture, "hidden door"]).await;

    let snapshot = ok(&app, "GET", &format!("/table/campaigns/{campaign}"), Value::Null).await;
    assert_eq!(snapshot["investigators"][0]["privateShown"]["pictureId"], picture);
    assert_eq!(snapshot["investigators"][1]["privateShown"], Value::Null);
    assert_eq!(snapshot["campaign"]["shownSeq"], 1);
    let line = "A picture was shown to Mara Quill only: hidden door.";
    assert!(snapshot["feed"].as_array().unwrap().iter().any(|entry| entry["body"] == line));

    ok(&app, "POST", &show, json!({ "kind": "text", "text": "For Tobias.", "investigatorId": second })).await;
    ok(&app, "POST", &show, json!({ "kind": "clear", "investigatorId": first })).await;
    let mine = ok(&app, "GET", &format!("/table/play/{first}"), Value::Null).await;
    assert_eq!(mine["privateShown"], Value::Null);
    assert_eq!(mine["privateShownSeq"], 3);
    assert_eq!(mine["shown"]["text"], "Everyone sees the gate.");
    let other = ok(&app, "GET", &format!("/table/play/{second}"), Value::Null).await;
    assert_eq!(other["privateShown"]["text"], "For Tobias.");
    sweep(&[&campaign]).await;
}

#[tokio::test]
async fn a_private_send_to_another_campaign_is_refused() {
    let Some(app) = boot().await else { return };
    let (campaign, _) = new_campaign(&app).await;
    let (other, other_code) = new_campaign(&app).await;
    let stranger = seat(&app, &other_code, "Ines Varro").await;

    let body = json!({ "kind": "text", "text": SECRET, "investigatorId": stranger });
    let path = format!("/table/campaigns/{campaign}/show");
    let refused = call(&app, "POST", &path, "application/json", Body::from(body.to_string())).await;
    assert_eq!(refused.0, StatusCode::NOT_FOUND);

    let snapshot = ok(&app, "GET", &format!("/table/campaigns/{campaign}"), Value::Null).await;
    assert_eq!(snapshot["campaign"]["shown"], Value::Null);
    assert_eq!(snapshot["campaign"]["shownSeq"], 0);
    assert_eq!(snapshot["feed"], json!([]));
    let theirs = ok(&app, "GET", &format!("/table/play/{stranger}"), Value::Null).await;
    assert_eq!(theirs["privateShown"], Value::Null);
    sweep(&[&campaign, &other]).await;
}

/// Description: Checks the whole reply of every route a phone reads for words it may not hold.
/// Inputs:
/// - `app`: the server's routes.
/// - `investigator`: the investigator whose phone is checked.
/// - `code`: the campaign's join code.
/// - `secrets`: the words that belong to another phone.
/// Outputs: none. It panics when a reply holds one of the words, or when the phone's own private
/// item is not empty.
async fn phone_holds_nothing_of(app: &Router, investigator: &str, code: &str, secrets: &[&str]) {
    let play = format!("/table/play/{investigator}");
    let roll = Body::from(json!({ "subject": "Luck", "rolled": 50 }).to_string());
    let replies = [
        call(app, "GET", &play, "application/json", Body::empty()).await,
        call(app, "GET", &format!("/table/join/{code}"), "application/json", Body::empty()).await,
        call(app, "POST", &format!("{play}/rolls"), "application/json", roll).await,
    ];
    for (status, text) in &replies {
        assert_eq!(*status, StatusCode::OK, "{text}");
        for secret in secrets {
            assert!(!text.contains(secret), "another phone's item is in: {text}");
        }
    }
    let snapshot: Value = serde_json::from_str(&replies[0].1).unwrap();
    assert_eq!(snapshot["privateShown"], Value::Null);
    assert_eq!(snapshot["privateShownSeq"], 0);
}

/// Description: Removes the campaigns a test made, with the investigators seated at them and the
/// characters those investigators were made from, so that a test leaves the database as it
/// found it.
/// Inputs:
/// - `campaigns`: the ids of the campaigns to remove.
/// Outputs: none. It reads `DATABASE_URL`, and panics when the database refuses.
async fn sweep(campaigns: &[&str]) {
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let pool = db::connect(&url, 1).await.expect("connect");
    let campaigns: Vec<String> = campaigns.iter().map(|id| id.to_string()).collect();
    let characters: Vec<String> =
        sqlx::query_scalar("SELECT character_id::text FROM table_investigators WHERE campaign_id::text = ANY($1)")
            .bind(&campaigns)
            .fetch_all(&pool)
            .await
            .expect("find the characters");
    sqlx::query("DELETE FROM table_campaigns WHERE id::text = ANY($1)")
        .bind(&campaigns)
        .execute(&pool)
        .await
        .expect("remove the campaigns");
    sqlx::query("DELETE FROM characters WHERE id::text = ANY($1)")
        .bind(&characters)
        .execute(&pool)
        .await
        .expect("remove the characters");
}

/// Description: Connects to the test database and builds the server's routes.
/// Inputs: none. It reads `DATABASE_URL`.
/// Outputs: the routes, or `None` when no database is configured.
async fn boot() -> Option<Router> {
    let url = std::env::var("DATABASE_URL").ok().filter(|v| !v.is_empty());
    let Some(url) = url else {
        eprintln!("DATABASE_URL not set - skipping the private show test");
        return None;
    };
    let pool = db::connect(&url, 4).await.expect("connect");
    db::migrate(&pool).await.expect("migrate");
    db::sync_content_pack(&pool, &starter_pack_file()).await.expect("publish content");
    let catalog = db::load_catalog(&pool, db::DEFAULT_PACK_ID).await.expect("load catalog");
    let mut state = AppState::new(pool, catalog);
    state.keeper_key = KEY.into();
    Some(routes::router(state))
}

/// Description: Creates a campaign.
/// Inputs:
/// - `app`: the server's routes.
/// Outputs: the campaign's id and its join code.
async fn new_campaign(app: &Router) -> (String, String) {
    let made = ok(app, "POST", "/table/campaigns", json!({ "name": "Private Show Test" })).await;
    let field = |key: &str| made[key].as_str().unwrap().to_string();
    (field("id"), field("joinCode"))
}

/// Description: Makes a finished investigator through the signup routes and seats them.
/// Inputs:
/// - `app`: the server's routes.
/// - `code`: the campaign's join code.
/// - `name`: the investigator's name.
/// Outputs: the investigator's id at the table.
async fn seat(app: &Router, code: &str, name: &str) -> String {
    let draft = call(app, "POST", "/characters", "application/json", Body::empty()).await;
    let draft: Value = serde_json::from_str(&draft.1).unwrap();
    let id = draft["id"].as_str().unwrap();
    let answers = json!({
        "name": name,
        "ageBand": "prime",
        "careerId": "antiquarian",
        "hobbyIds": ["bookworm", "people-watching", "occult-curiosity", "urban-exploration"],
    });
    ok(app, "PATCH", &format!("/characters/{id}"), answers).await;
    for ceremony in ["characteristics", "edu_checks", "luck"] {
        ok(app, "POST", &format!("/characters/{id}/roll"), json!({ "ceremony": ceremony })).await;
    }
    ok(app, "POST", &format!("/characters/{id}/finalize"), Value::Null).await;
    let seat = ok(app, "POST", &format!("/table/join/{code}"), json!({ "characterId": id })).await;
    seat["investigatorId"].as_str().unwrap().to_string()
}

/// Description: Sends a JSON request that must succeed.
/// Inputs:
/// - `app`: the server's routes.
/// - `method`, `path`: the request line.
/// - `body`: the JSON to send, or null for no body.
/// Outputs: the reply's JSON. It panics on any status that is not a success.
async fn ok(app: &Router, method: &str, path: &str, body: Value) -> Value {
    let sent = if body.is_null() { Body::empty() } else { Body::from(body.to_string()) };
    let (status, text) = call(app, method, path, "application/json", sent).await;
    assert!(status.is_success(), "{method} {path}: {status} {text}");
    serde_json::from_str(&text).unwrap_or(Value::Null)
}

/// Description: Sends one request to the routes. Only the Keeper's routes get the Keeper's key.
/// Inputs:
/// - `app`: the server's routes.
/// - `method`, `path`, `content_type`, `body`: the request.
/// Outputs: the reply's status and its whole body as text.
async fn call(app: &Router, method: &str, path: &str, content_type: &str, body: Body) -> (StatusCode, String) {
    let mut request = Request::builder().method(method).uri(path).header("content-type", content_type);
    if path.starts_with("/table/campaigns") {
        request = request.header(routes::table::KEEPER_KEY_HEADER, KEY);
    }
    let response = app.clone().oneshot(request.body(body).unwrap()).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

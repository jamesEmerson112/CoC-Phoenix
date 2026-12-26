//! Tests the clue file on each phone and the Keeper's clue states. They drive the real routes in
//! process against a database, and are skipped without `DATABASE_URL`.
//!
//! APIs:
//! - `a_private_entry_is_in_one_clue_file_only`: no reply to another phone holds any part of it
//! - `a_clue_file_starts_when_the_investigator_joins`: a late phone, a clear, and the made title
//! - `a_picture_entry_outlives_its_picture`: an emptied, a refilled and a removed slot
//! - `clue_states_change_and_survive_an_import`: the Keeper's clues, and what the phones get

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::Router;
use coc_phoenix::content::starter_pack_file;
use coc_phoenix::{db, routes, AppState};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

/// Description: The Keeper's key these tests use.
const KEY: &str = "test-keeper-key";

/// Description: A small invented story with a clue before the first node, one under a stage and
/// two under nodes.
const STORY: &str = "# The Silent Buoy\n\n- Clue **The Missing Bell** Sold in spring.\n\n\
# Stage 1: The Harbour\n\n- Clue **Tar on the Rail**\n\n\
## The Slipway\n\n- Clue **A Second Rope** Tied by a left hand.\n- [Row out](#the-buoy)\n\n\
## The Buoy\n\n- Clue **Scratched Tally** Nineteen marks.\n";

#[tokio::test]
async fn a_private_entry_is_in_one_clue_file_only() {
    let Some((app, pool)) = boot().await else { return };
    let (campaign, code) = new_campaign(&app).await;
    let first = seat(&app, &code, "Mara Quill").await;
    let second = seat(&app, &code, "Tobias Fenn").await;
    let show = format!("/table/campaigns/{campaign}/show");
    let picture = file_picture(&app, &campaign, "cellar-stair").await;

    ok(&app, "POST", &show, json!({ "kind": "text", "title": "The Gate", "text": "It is open." })).await;
    let secret = json!({ "kind": "text", "title": "A Folded Letter", "text": "Burn this, Mara.", "investigatorId": first.0 });
    ok(&app, "POST", &show, secret).await;
    ok(&app, "POST", &show, json!({ "kind": "picture", "pictureId": picture, "investigatorId": first.0 })).await;

    let mine = handouts(&app, &first.0).await;
    let titles: Vec<&str> = mine.iter().map(|entry| entry["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["cellar stair", "A Folded Letter", "The Gate"]);
    assert_eq!(mine[0]["pictureId"], picture);
    assert_eq!(mine[0]["slotKind"], "location");
    assert_eq!(mine[1]["text"], "Burn this, Mara.");
    let marks: Vec<&Value> = mine.iter().map(|entry| &entry["private"]).collect();
    assert_eq!(marks, [true, true, false]);

    let secrets = [
        "Burn this", "A Folded Letter", picture.as_str(), "cellar stair",
        mine[0]["id"].as_str().unwrap(), mine[1]["id"].as_str().unwrap(),
    ];
    for (route, reply) in phone_replies(&app, &second, &code).await {
        for secret in secrets {
            assert!(!reply.contains(secret), "{route} gives another phone {secret}: {reply}");
        }
    }
    let theirs = handouts(&app, &second.0).await;
    assert_eq!(theirs.len(), 1);
    assert_eq!(theirs[0]["title"], "The Gate");

    let snapshot = ok(&app, "GET", &format!("/table/campaigns/{campaign}"), Value::Null).await;
    assert_eq!(snapshot["investigators"][0]["handoutCount"], 3);
    assert_eq!(snapshot["investigators"][1]["handoutCount"], 1);
    sweep(&pool, &[&campaign]).await;
}

#[tokio::test]
async fn a_clue_file_starts_when_the_investigator_joins() {
    let Some((app, pool)) = boot().await else { return };
    let (campaign, code) = new_campaign(&app).await;
    let base = format!("/table/campaigns/{campaign}");
    let early = seat(&app, &code, "Mara Quill").await;
    let untitled = json!({ "kind": "text", "title": "", "text": "The tide is out." });
    ok(&app, "POST", &format!("{base}/show"), untitled.clone()).await;
    ok(&app, "POST", &format!("{base}/show"), json!({ "kind": "clear" })).await;
    ok(&app, "POST", &format!("{base}/show"), json!({ "kind": "clear", "investigatorId": early.0 })).await;

    let late = seat(&app, &code, "Tobias Fenn").await;
    assert_eq!(handouts(&app, &late.0).await, Vec::<Value>::new());
    import(&app, &campaign, STORY).await;
    ok(&app, "POST", &format!("{base}/show"), untitled).await;
    assert_eq!(handouts(&app, &late.0).await.len(), 1);

    let all = handouts(&app, &early.0).await;
    assert_eq!(all.len(), 2, "a clear is not an entry");
    assert_eq!((&all[0]["title"], &all[0]["named"]), (&json!("The Slipway"), &json!(false)));
    assert_eq!(all[1]["title"], "From the Keeper");
    sweep(&pool, &[&campaign]).await;
}

#[tokio::test]
async fn a_picture_entry_outlives_its_picture() {
    let Some((app, pool)) = boot().await else { return };
    let (campaign, code) = new_campaign(&app).await;
    let phone = seat(&app, &code, "Mara Quill").await;
    let show = format!("/table/campaigns/{campaign}/show");
    let slot = format!("/table/campaigns/{campaign}/pictures/location/lamp-room/file");
    let picture = file_picture(&app, &campaign, "lamp-room").await;
    let sent = json!({ "kind": "picture", "pictureId": picture });
    ok(&app, "POST", &show, sent.clone()).await;
    assert_eq!(handouts(&app, &phone.0).await[0]["gone"], false);

    ok(&app, "DELETE", &slot, Value::Null).await;
    let emptied = &handouts(&app, &phone.0).await[0];
    assert_eq!((&emptied["title"], &emptied["gone"]), (&json!("lamp room"), &json!(true)));
    assert_eq!(emptied["pictureId"], Value::Null);

    assert_eq!(file_picture(&app, &campaign, "lamp-room").await, picture);
    assert_eq!(handouts(&app, &phone.0).await[0]["gone"], true, "a new picture was never sent");
    ok(&app, "POST", &show, sent).await;
    let entries = handouts(&app, &phone.0).await;
    assert_eq!((&entries[0]["gone"], &entries[1]["gone"]), (&json!(false), &json!(true)));

    sqlx::query("DELETE FROM table_pictures WHERE id = $1::uuid")
        .bind(&picture)
        .execute(&pool)
        .await
        .unwrap();
    let removed = handouts(&app, &phone.0).await;
    assert_eq!(removed.len(), 2);
    assert_eq!((&removed[0]["title"], &removed[0]["gone"]), (&json!("lamp room"), &json!(true)));
    sweep(&pool, &[&campaign]).await;
}

#[tokio::test]
async fn clue_states_change_and_survive_an_import() {
    let Some((app, pool)) = boot().await else { return };
    let (campaign, code) = new_campaign(&app).await;
    let base = format!("/table/campaigns/{campaign}");
    let phone = seat(&app, &code, "Mara Quill").await;
    assert_eq!(import(&app, &campaign, STORY).await["clues"], 4);

    let clues = clues_of(&app, &base).await;
    let slugs: Vec<&str> = clues.iter().map(|clue| clue["slug"].as_str().unwrap()).collect();
    assert_eq!(slugs, ["the-missing-bell", "tar-on-the-rail", "a-second-rope", "scratched-tally"]);
    assert!(clues.iter().all(|clue| clue["state"] == "hidden" && clue["changedAt"].is_null()));
    assert_eq!(clues[1]["stageIds"], json!(["stage-1-the-harbour"]));
    assert_eq!(clues[2]["nodeIds"], json!(["the-slipway"]));
    assert_eq!(clues[2]["remark"], "Tied by a left hand.");

    let rope = format!("{base}/clues/a-second-rope");
    ok(&app, "PUT", &rope, json!({ "state": "found" })).await;
    ok(&app, "PUT", &rope, json!({ "state": "found" })).await;
    ok(&app, "PUT", &format!("{base}/clues/scratched-tally"), json!({ "state": "hinted" })).await;
    let refused = |path: String, body: &'static str| {
        let app = app.clone();
        async move { call(&app, "PUT", &path, "application/json", Body::from(body)).await.0 }
    };
    assert_eq!(refused(rope.clone(), r#"{"state":"lost"}"#).await, StatusCode::BAD_REQUEST);
    assert_eq!(refused(format!("{base}/clues/nothing"), r#"{"state":"found"}"#).await, StatusCode::NOT_FOUND);
    let snapshot = ok(&app, "GET", &base, Value::Null).await;
    let lines: Vec<&Value> = snapshot["feed"].as_array().unwrap().iter().filter(|line| line["kind"] == "clue").collect();
    assert_eq!(lines.len(), 2, "setting the same state again writes nothing");
    assert_eq!(lines[1]["body"], "The clue A Second Rope was hidden and is now found.");
    let changed_at = clues_of(&app, &base).await[2]["changedAt"].clone();
    assert!(changed_at.is_string());

    let shorter = STORY.replace("- Clue **Scratched Tally** Nineteen marks.\n", "- Clue **Cold Lamp**\n");
    import(&app, &campaign, &shorter).await;
    let clues = clues_of(&app, &base).await;
    assert_eq!(clues.len(), 4);
    assert_eq!((&clues[2]["state"], &clues[2]["changedAt"]), (&json!("found"), &changed_at));
    assert_eq!((&clues[3]["slug"], &clues[3]["state"]), (&json!("cold-lamp"), &json!("hidden")));
    import(&app, &campaign, STORY).await;
    assert_eq!(clues_of(&app, &base).await[3]["state"], "hinted");

    for (route, reply) in phone_replies(&app, &phone, &code).await {
        for secret in ["Second Rope", "left hand", "Nineteen marks", "\"clues\""] {
            assert!(!reply.contains(secret), "{route} tells a phone about a clue: {reply}");
        }
    }
    sweep(&pool, &[&campaign]).await;
}

/// Description: Reads every route a phone uses, as one investigator's phone, and checks that the
/// Keeper's routes refuse it.
/// Inputs:
/// - `app`: the server's routes.
/// - `phone`: the investigator's id and the character's id.
/// - `code`: the campaign's join code.
/// Outputs: each route with its whole reply. It panics when a route fails.
async fn phone_replies(app: &Router, phone: &(String, String), code: &str) -> Vec<(String, String)> {
    let play = format!("/table/play/{}", phone.0);
    let join = format!("/table/join/{code}");
    let roll = json!({ "subject": "Luck", "rolled": 50 }).to_string();
    let again = json!({ "characterId": phone.1 }).to_string();
    let requests = [
        ("GET", play.clone(), String::new()),
        ("POST", format!("{play}/rolls"), roll),
        ("GET", join.clone(), String::new()),
        ("POST", join, again),
        ("GET", format!("/characters/{}", phone.1), String::new()),
        ("GET", "/content/careers".to_string(), String::new()),
        ("GET", "/content/hobbies".to_string(), String::new()),
        ("GET", "/play".to_string(), String::new()),
    ];
    let mut replies = Vec::new();
    for (method, path, body) in requests {
        let (status, text) = call(app, method, &path, "application/json", Body::from(body)).await;
        assert_eq!(status, StatusCode::OK, "{method} {path}: {text}");
        replies.push((format!("{method} {path}"), text));
    }
    let request = Request::builder().uri("/table/campaigns").body(Body::empty()).unwrap();
    let keyless = app.clone().oneshot(request).await.unwrap();
    assert_eq!(keyless.status(), StatusCode::UNAUTHORIZED);
    replies
}

/// Description: Reads one phone's clue file.
/// Inputs:
/// - `app`: the server's routes.
/// - `investigator`: the investigator whose phone it is.
/// Outputs: the entries, newest first.
async fn handouts(app: &Router, investigator: &str) -> Vec<Value> {
    let play = ok(app, "GET", &format!("/table/play/{investigator}"), Value::Null).await;
    play["handouts"].as_array().unwrap().clone()
}

/// Description: Reads the Keeper's list of clues.
/// Inputs:
/// - `app`: the server's routes.
/// - `base`: the campaign's path.
/// Outputs: the clues in story order.
async fn clues_of(app: &Router, base: &str) -> Vec<Value> {
    ok(app, "GET", base, Value::Null).await["clues"].as_array().unwrap().clone()
}

/// Description: Imports a story into a campaign.
/// Inputs:
/// - `app`: the server's routes.
/// - `campaign`: the campaign's id.
/// - `story`: the story file's text.
/// Outputs: the import's reply. It panics when the story is refused.
async fn import(app: &Router, campaign: &str, story: &str) -> Value {
    let path = format!("/table/campaigns/{campaign}/story");
    let (status, text) = call(app, "PUT", &path, "text/plain", Body::from(story.to_string())).await;
    assert_eq!(status, StatusCode::OK, "{text}");
    serde_json::from_str(&text).unwrap()
}

/// Description: Files a picture in a location slot.
/// Inputs:
/// - `app`: the server's routes.
/// - `campaign`: the campaign's id.
/// - `slug`: the slot's id.
/// Outputs: the picture slot's id.
async fn file_picture(app: &Router, campaign: &str, slug: &str) -> String {
    let path = format!("/table/campaigns/{campaign}/pictures/location/{slug}/file");
    let (status, text) = call(app, "PUT", &path, "image/png", Body::from("not a real picture")).await;
    assert_eq!(status, StatusCode::OK, "{text}");
    let filed: Value = serde_json::from_str(&text).unwrap();
    filed["id"].as_str().unwrap().to_string()
}

/// Description: Removes the campaigns a test made, with the investigators seated at them and the
/// characters those investigators were made from, so that a test leaves the database as it
/// found it.
/// Inputs:
/// - `pool`: the database.
/// - `campaigns`: the ids of the campaigns to remove.
/// Outputs: none. It panics when the database refuses.
async fn sweep(pool: &PgPool, campaigns: &[&str]) {
    let campaigns: Vec<String> = campaigns.iter().map(|id| id.to_string()).collect();
    let characters: Vec<String> =
        sqlx::query_scalar("SELECT character_id::text FROM table_investigators WHERE campaign_id::text = ANY($1)")
            .bind(&campaigns)
            .fetch_all(pool)
            .await
            .expect("find the characters");
    sqlx::query("DELETE FROM table_campaigns WHERE id::text = ANY($1)")
        .bind(&campaigns)
        .execute(pool)
        .await
        .expect("remove the campaigns");
    sqlx::query("DELETE FROM characters WHERE id::text = ANY($1)")
        .bind(&characters)
        .execute(pool)
        .await
        .expect("remove the characters");
}

/// Description: Connects to the test database and builds the server's routes.
/// Inputs: none. It reads `DATABASE_URL`.
/// Outputs: the routes and the pool, or `None` when no database is configured.
async fn boot() -> Option<(Router, PgPool)> {
    let url = std::env::var("DATABASE_URL").ok().filter(|v| !v.is_empty());
    let Some(url) = url else {
        eprintln!("DATABASE_URL not set - skipping the clue file test");
        return None;
    };
    let pool = db::connect(&url, 4).await.expect("connect");
    db::migrate(&pool).await.expect("migrate");
    db::sync_content_pack(&pool, &starter_pack_file()).await.expect("publish content");
    let catalog = db::load_catalog(&pool, db::DEFAULT_PACK_ID).await.expect("load catalog");
    let mut state = AppState::new(pool.clone(), catalog);
    state.keeper_key = KEY.into();
    Some((routes::router(state), pool))
}

/// Description: Creates a campaign.
/// Inputs:
/// - `app`: the server's routes.
/// Outputs: the campaign's id and its join code.
async fn new_campaign(app: &Router) -> (String, String) {
    let made = ok(app, "POST", "/table/campaigns", json!({ "name": "Clue File Test" })).await;
    let field = |key: &str| made[key].as_str().unwrap().to_string();
    (field("id"), field("joinCode"))
}

/// Description: Makes a finished investigator through the signup routes and seats them.
/// Inputs:
/// - `app`: the server's routes.
/// - `code`: the campaign's join code.
/// - `name`: the investigator's name.
/// Outputs: the investigator's id at the table, and the character's id.
async fn seat(app: &Router, code: &str, name: &str) -> (String, String) {
    let draft = ok(app, "POST", "/characters", Value::Null).await;
    let id = draft["id"].as_str().unwrap().to_string();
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
    (seat["investigatorId"].as_str().unwrap().to_string(), id)
}

/// Description: Sends a JSON request that must succeed.
/// Inputs:
/// - `app`: the server's routes.
/// - `method`, `path`: the request line.
/// - `body`: the JSON to send, or null for no body.
/// Outputs: the reply's JSON, or null for an empty reply. It panics on any status that is not a
/// success.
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

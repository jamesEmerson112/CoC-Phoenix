//! Drives the game clock, the timed events and the action timeline through the routes, against a
//! live database. Skipped unless `DATABASE_URL` is set, like the other database tests.
//!
//! Contents:
//! - `Table`: one campaign with two investigators, removed again at the end of a test
//! - the tests, which each walk through one part of the feature

use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use coc_phoenix::content::starter_pack_file;
use coc_phoenix::routes::{router, table::KEEPER_KEY_HEADER};
use coc_phoenix::{db, AppState};
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

/// Description: An invented story with a timed event that no node leads to, and an action that
/// costs half an hour.
const STORY: &str = "\
# The Drowned Mill

- At **13:00** [The weir gives way](#the-flood) From wherever they are.

## The Bank

- [Climb down to the wheel](#the-wheel) (30 min) The stones are slick.
- [Shout across](#the-wheel)

## The Wheel

## The Flood
";

/// Description: One campaign with two investigators, and a way to call the server.
/// Fields:
/// - `app`: the server's routes.
/// - `pool`: the database.
/// - `key`: the Keeper's key.
/// - `id`: the campaign.
/// - `seats`: the two investigators' ids.
/// - `characters`: the characters behind them.
struct Table {
    app: Router,
    pool: PgPool,
    key: String,
    id: String,
    seats: Vec<String>,
    characters: Vec<Uuid>,
}

impl Table {
    /// Description: Makes the campaign, imports the story and seats Ada and Ben.
    /// Inputs: none.
    /// Outputs: the table, or `None` when no database is configured.
    async fn open() -> Option<Table> {
        let url = std::env::var("DATABASE_URL").ok().filter(|v| !v.is_empty())?;
        let pool = db::connect(&url, 4).await.expect("connect");
        db::migrate(&pool).await.expect("migrate");
        db::sync_content_pack(&pool, &starter_pack_file()).await.expect("publish content");
        let catalog = db::load_catalog(&pool, db::DEFAULT_PACK_ID).await.expect("load catalog");
        let state = AppState::new(pool.clone(), catalog);
        let mut table = Table {
            key: state.keeper_key.to_string(),
            app: router(state),
            pool,
            id: String::new(),
            seats: Vec::new(),
            characters: Vec::new(),
        };

        let made = table.ok(Method::POST, "/table/campaigns", json!({ "name": "Clock test" })).await;
        table.id = text(&made["id"]);
        let code = text(&made["joinCode"]);
        let story = Request::put(format!("/table/campaigns/{}/story", table.id))
            .header(KEEPER_KEY_HEADER, &table.key)
            .body(Body::from(STORY))
            .unwrap();
        assert_eq!(table.app.clone().oneshot(story).await.unwrap().status(), StatusCode::OK);

        for (name, dexterity) in [("Ada", 50), ("Ben", 50)] {
            let character = Uuid::new_v4();
            let sheet = json!({
                "name": name,
                "characteristics": [{ "id": "dex", "name": "Dexterity", "value": dexterity }],
                "skills": [],
                "derived": { "hitPoints": 10, "sanity": 50, "luck": 50, "magicPoints": 10 },
            });
            sqlx::query(
                "INSERT INTO characters (id, answers, content_pack_id, status, sheet, finalized_at) \
                 VALUES ($1, '{}'::jsonb, $2, 'finalized', $3, now())",
            )
            .bind(character)
            .bind(db::DEFAULT_PACK_ID)
            .bind(sheet)
            .execute(&table.pool)
            .await
            .expect("store a character");
            table.characters.push(character);
            let seat = table
                .ok(Method::POST, &format!("/table/join/{code}"), json!({ "characterId": character }))
                .await;
            table.seats.push(text(&seat["investigatorId"]));
        }
        Some(table)
    }

    /// Description: Removes what the test stored.
    /// Inputs: none.
    /// Outputs: none.
    async fn close(self) {
        sqlx::query("DELETE FROM table_campaigns WHERE id = $1::uuid")
            .bind(&self.id)
            .execute(&self.pool)
            .await
            .expect("remove the campaign");
        sqlx::query("DELETE FROM characters WHERE id = ANY($1)")
            .bind(&self.characters)
            .execute(&self.pool)
            .await
            .expect("remove the characters");
    }

    /// Description: Calls the server with the Keeper's key.
    /// Inputs:
    /// - `method`, `path`: the request. A path that does not start with `/` is under the campaign.
    /// - `body`: the JSON body.
    /// Outputs: the status and the reply.
    async fn call(&self, method: Method, path: &str, body: Value) -> (StatusCode, Value) {
        let path = match path.strip_prefix('/') {
            Some(_) => path.to_string(),
            None => format!("/table/campaigns/{}/{path}", self.id),
        };
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(KEEPER_KEY_HEADER, &self.key)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    /// Description: Calls the server and expects it to agree.
    /// Inputs: the same as `call`.
    /// Outputs: the reply.
    async fn ok(&self, method: Method, path: &str, body: Value) -> Value {
        let (status, reply) = self.call(method, path, body).await;
        assert_eq!(status, StatusCode::OK, "{path}: {reply}");
        reply
    }

    /// Description: Reads the campaign as the Keeper's screen does.
    /// Inputs: none.
    /// Outputs: the reply.
    async fn keeper(&self) -> Value {
        self.ok(Method::GET, &format!("/table/campaigns/{}", self.id), json!({})).await
    }

    /// Description: Reads the room as one phone does.
    /// Inputs:
    /// - `seat`: the investigator's position, 0 for Ada and 1 for Ben.
    /// Outputs: the reply.
    async fn phone(&self, seat: usize) -> Value {
        self.ok(Method::GET, &format!("/table/play/{}", self.seats[seat]), json!({})).await
    }
}

/// Description: Reads a JSON string.
/// Inputs:
/// - `value`: the JSON value.
/// Outputs: its text, or an empty string.
fn text(value: &Value) -> String {
    value.as_str().unwrap_or("").to_string()
}

#[tokio::test]
async fn an_action_costs_time_once_and_a_timed_event_waits_for_the_keeper() {
    let Some(table) = Table::open().await else { return };
    let clock = table.keeper().await["clock"].clone();
    assert_eq!((clock["day"].as_i64(), clock["time"].as_str()), (Some(1), Some("12:00")));
    assert_eq!(clock["events"][0]["state"], "coming");
    assert_eq!(clock["events"][0]["inMinutes"], 60);

    let climb = json!({ "nodeId": "the-wheel", "via": { "from": "the-bank", "exit": 0 } });
    table.ok(Method::POST, "node", climb.clone()).await;
    table.ok(Method::POST, "node", climb).await;
    let snap = table.keeper().await;
    assert_eq!(snap["clock"]["time"], "12:30");
    assert_eq!(snap["campaign"]["currentNodeId"], "the-wheel");
    let wrong = json!({ "nodeId": "the-flood", "via": { "from": "the-bank", "exit": 0 } });
    assert_eq!(table.call(Method::POST, "node", wrong).await.0, StatusCode::BAD_REQUEST);

    table.ok(Method::POST, "clock/advance", json!({ "minutes": 30 })).await;
    let snap = table.keeper().await;
    assert_eq!(snap["clock"]["events"][0]["state"], "due");
    assert_eq!(snap["campaign"]["currentNodeId"], "the-wheel");
    assert_eq!(snap["feed"][0]["body"], "The clock moved 30 minutes to 13:00 on day 1.");

    let key = snap["clock"]["events"][0]["key"].clone();
    table.ok(Method::POST, "node", json!({ "nodeId": "the-flood", "via": { "event": key } })).await;
    let snap = table.keeper().await;
    assert_eq!(snap["clock"]["events"][0]["state"], "gone");
    assert_eq!(snap["campaign"]["currentNodeId"], "the-flood");
    let back = table.ok(Method::POST, "clock/events", json!({ "key": key, "action": "restore" })).await;
    assert_eq!(back["events"][0]["state"], "due");
    table.close().await;
}

#[tokio::test]
async fn the_phones_see_the_time_only_while_the_keeper_lets_them() {
    let Some(table) = Table::open().await else { return };
    table.ok(Method::PUT, "clock", json!({ "day": 2, "time": "17:45" })).await;
    assert_eq!(table.phone(0).await["clock"], json!({ "day": 2, "time": "17:45" }));
    table.ok(Method::PUT, "clock/settings", json!({ "onPhones": false })).await;
    assert_eq!(table.phone(0).await["clock"], Value::Null);
    let late = table.call(Method::PUT, "clock", json!({ "day": 2, "time": "25:00" })).await;
    assert_eq!(late.0, StatusCode::BAD_REQUEST);
    table.close().await;
}

#[tokio::test]
async fn a_fast_hidden_actor_acts_three_times_for_each_action_of_the_others() {
    let Some(table) = Table::open().await else { return };
    table.ok(Method::POST, "encounter", json!({})).await;
    assert_eq!(table.call(Method::POST, "encounter", json!({})).await.0, StatusCode::CONFLICT);
    table
        .ok(Method::POST, "encounter/actors", json!({ "name": "Weir Hound", "speed": 150 }))
        .await;

    let mut counts: std::collections::BTreeMap<String, i32> = std::collections::BTreeMap::new();
    for _ in 0..16 {
        let encounter = table.ok(Method::POST, "encounter/next", json!({})).await;
        assert_eq!(table.call(Method::POST, "encounter/next", json!({})).await.0, StatusCode::CONFLICT);
        let actor = &encounter["actors"][0];
        assert_eq!(actor["due"], true);
        *counts.entry(text(&actor["name"])).or_insert(0) += 1;

        for seat in 0..2 {
            let phone = table.phone(seat).await;
            assert!(!phone.to_string().contains("Weir Hound"));
            let hidden: Vec<&Value> = phone["encounter"]["next"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|entry| entry["name"] == "???")
                .collect();
            assert_eq!(hidden.len(), 1);
            assert!(hidden[0]["speed"].is_null() && hidden[0]["nextMs"].is_null());
        }
        let done = format!("encounter/actors/{}/done", text(&actor["id"]));
        table.ok(Method::POST, &done, json!({})).await;
        while let Some(also) = table.keeper().await["encounter"]["actors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["due"] == true)
        {
            *counts.entry(text(&also["name"])).or_insert(0) += 1;
            let done = format!("encounter/actors/{}/done", text(&also["id"]));
            table.ok(Method::POST, &done, json!({})).await;
            assert_eq!(table.call(Method::POST, &done, json!({})).await.0, StatusCode::CONFLICT);
        }
    }
    let ada = counts["Ada"];
    assert_eq!(counts["Ben"], ada);
    assert_eq!(counts["Weir Hound"], 3 * ada, "{counts:?}");
    table.close().await;
}

#[tokio::test]
async fn slow_actions_delays_and_the_end_of_an_encounter_move_the_right_clocks() {
    let Some(table) = Table::open().await else { return };
    table.ok(Method::POST, "encounter", json!({})).await;
    let encounter = table.ok(Method::POST, "encounter/next", json!({})).await;
    assert_eq!(encounter["nowMs"], 10_000);
    assert_eq!(encounter["actors"][0]["name"], "Ada");
    assert_eq!(table.phone(0).await["encounter"]["mine"]["due"], true);
    let ada = format!("encounter/actors/{}", text(&encounter["actors"][0]["id"]));
    let ben = format!("encounter/actors/{}", text(&encounter["actors"][1]["id"]));

    table.ok(Method::POST, &format!("{ada}/done"), json!({ "slow": true })).await;
    let encounter = table.ok(Method::POST, &format!("{ben}/delay"), json!({ "seconds": 100 })).await;
    let next: Vec<i64> = encounter["actors"].as_array().unwrap().iter().map(|a| a["nextMs"].as_i64().unwrap()).collect();
    assert_eq!(next, [30_000, 110_000]);
    let encounter = table.ok(Method::PATCH, &ben, json!({ "speed": 100 })).await;
    assert_eq!(encounter["actors"][1]["nextMs"], 60_000);
    table.ok(Method::DELETE, &ada, json!({})).await;
    table.ok(Method::POST, "encounter/next", json!({})).await;

    let ended = table.ok(Method::DELETE, "encounter", json!({})).await;
    assert_eq!(ended["minutesAdded"], 1);
    let snap = table.keeper().await;
    assert_eq!(snap["encounter"], Value::Null);
    assert_eq!(snap["clock"]["time"], "12:01");
    table.close().await;
}

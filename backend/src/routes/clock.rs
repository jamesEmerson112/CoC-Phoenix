//! The game clock's endpoints: moving a campaign's clock, the story's timed events, and what the
//! two screens show of them.
//! Every route here needs the Keeper's key.
//!
//! APIs:
//! - `router`: every clock route under `/table`
//! - `keeper_clock`: the clock as the Keeper's screen receives it
//! - `phone_clock`: the clock as a phone receives it
//! - `Via`, `before_move`: the time cost or the timed event behind a move to another node

use super::table::{add_feed, not_found_on_missing_campaign, require_keeper};
use crate::clock::{self, game_time, span_text, time_text};
use crate::error::{AppError, AppResult};
use crate::extract::{AppJson, AppPath};
use crate::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::{post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool, Row};
use std::collections::BTreeMap;
use uuid::Uuid;

/// Description: The most minutes one request can move the clock. It is one week.
const MAX_ADVANCE_MINUTES: i64 = 10_080;

/// Description: The body of a request to move the clock forward.
/// Fields:
/// - `minutes`: how far, in minutes.
#[derive(Debug, Deserialize)]
struct Advance {
    minutes: i64,
}

/// Description: The body of a request to set the clock.
/// Fields:
/// - `day`: the day number, counted from 1.
/// - `time`: the time on the 24-hour clock, such as `17:45`.
#[derive(Debug, Deserialize)]
struct SetClock {
    day: i64,
    time: String,
}

/// Description: The body of a request to change the campaign's clock settings. A field that is
/// left out keeps its value.
/// Fields:
/// - `on_phones`: whether the phones see the day and the time.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsBody {
    on_phones: Option<bool>,
}

/// Description: The body of a request about one timed event.
/// Fields:
/// - `key`: the event's key, from the compiled story.
/// - `action`: `dismiss`, or `restore` to list a done event again.
#[derive(Debug, Deserialize)]
struct EventBody {
    key: String,
    action: String,
}

/// Description: What led the table to a node, for the moves that touch the game clock. A move
/// that names neither an action nor an event leaves the clock alone.
/// Fields:
/// - `from`: the id of the node whose action was taken.
/// - `exit`: the action's position among that node's actions, counted from 0.
/// - `event`: the key of the timed event the table goes to.
#[derive(Debug, Default, Deserialize)]
pub struct Via {
    from: Option<String>,
    exit: Option<usize>,
    event: Option<String>,
}

/// Description: One campaign's clock row.
/// Fields:
/// - `world_seconds`: the seconds since midnight at the start of day 1.
/// - `on_phones`: whether the phones see the day and the time.
struct ClockRow {
    world_seconds: i64,
    on_phones: bool,
}

/// Description: Builds every route of the game clock.
/// Inputs: none.
/// Outputs: a router to nest under `/table`.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/campaigns/:id/clock", put(set_clock))
        .route("/campaigns/:id/clock/advance", post(advance))
        .route("/campaigns/:id/clock/settings", put(put_settings))
        .route("/campaigns/:id/clock/events", post(change_event))
}

/// Description: Gives the Keeper's screen the campaign's clock, its settings and its events.
/// Inputs:
/// - `pool`: the database pool.
/// - `campaign_id`: the campaign.
/// Outputs: the clock as JSON.
pub async fn keeper_clock(pool: &PgPool, campaign_id: Uuid) -> AppResult<Value> {
    let mut conn = pool.acquire().await?;
    let row = load_clock(&mut conn, campaign_id, false).await?;
    let mut reply = when_json(row.world_seconds);
    reply["onPhones"] = json!(row.on_phones);
    reply["events"] = Value::Array(events_json(&mut conn, campaign_id, row.world_seconds).await?);
    Ok(reply)
}

/// Description: Gives a phone the day and the time.
/// Inputs:
/// - `pool`: the database pool.
/// - `campaign_id`: the campaign.
/// Outputs: the day and the time as JSON, or null while the Keeper hides them from the phones.
pub async fn phone_clock(pool: &PgPool, campaign_id: Uuid) -> AppResult<Value> {
    let mut conn = pool.acquire().await?;
    let row = load_clock(&mut conn, campaign_id, false).await?;
    Ok(if row.on_phones { when_json(row.world_seconds) } else { Value::Null })
}

/// Description: Does what a move to another node means for the game clock. An action with a time
/// cost moves the clock by it, and a timed event is marked as done.
/// Inputs:
/// - `pool`: the database pool.
/// - `campaign_id`: the campaign.
/// - `node_id`: the node the table moves to.
/// - `via`: the action or the event that leads there.
/// Outputs: nothing on success. An action or an event that does not lead to the node is refused.
/// Constraints: it stores the new current node in the same transaction, and an action costs time
/// only while the table is still at the action's own node. A second click that was sent before
/// the screen was redrawn therefore costs nothing.
pub async fn before_move(pool: &PgPool, campaign_id: Uuid, node_id: &str, via: &Via) -> AppResult<()> {
    if via.exit.is_none() && via.event.is_none() {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    let clock_row = load_clock(&mut tx, campaign_id, true).await?;
    let row = sqlx::query("SELECT current_node_id, story_graph FROM table_campaigns WHERE id = $1 FOR UPDATE")
        .bind(campaign_id)
        .fetch_one(&mut *tx)
        .await?;
    let current: Option<String> = row.try_get("current_node_id")?;
    let graph: Value = row.try_get::<Option<Value>, _>("story_graph")?.unwrap_or(Value::Null);

    if let Some(position) = via.exit {
        let from = via.from.as_deref().unwrap_or("");
        let exit = list(&graph, "nodes")
            .iter()
            .find(|node| node["id"] == from)
            .and_then(|node| list(node, "exits").get(position))
            .filter(|exit| exit["target"] == node_id)
            .ok_or_else(|| AppError::bad_request("that node has no such action"))?;
        let cost = exit["costMinutes"].as_i64().unwrap_or(0);
        if cost > 0 && current.as_deref() == Some(from) {
            let seconds = clock_row.world_seconds + cost * clock::MINUTE_SECONDS;
            store_time(&mut tx, campaign_id, seconds).await?;
            let line = format!(
                "\"{}\" took {}. The clock moved to {}.",
                exit["label"].as_str().unwrap_or(""),
                span_text(cost),
                when_text(seconds)
            );
            add_feed(&mut *tx, campaign_id, "clock", &line).await?;
        }
    }
    if let Some(key) = &via.event {
        let event = find_event(&graph, key)?;
        if event["target"] != node_id {
            return Err(AppError::bad_request("that event leads to another node"));
        }
        mark_event(&mut tx, campaign_id, key, "gone").await?;
        let line = format!("The timed event came: {}.", event_text(event));
        add_feed(&mut *tx, campaign_id, "clock", &line).await?;
    }

    sqlx::query("UPDATE table_campaigns SET current_node_id = $2 WHERE id = $1")
        .bind(campaign_id)
        .bind(node_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Description: Moves the clock forward.
/// Inputs: the shared state, the Keeper's key, the campaign id, and the minutes.
/// Outputs: the new day and time.
/// Constraints: one request moves the clock by at least a minute and at most a week.
async fn advance(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
    AppJson(body): AppJson<Advance>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    if !(1..=MAX_ADVANCE_MINUTES).contains(&body.minutes) {
        return Err(AppError::bad_request("minutes must be from 1 to 10080"));
    }
    let mut tx = state.pool.begin().await?;
    let row = load_clock(&mut tx, id, true).await?;
    let seconds = store_time(&mut tx, id, row.world_seconds + body.minutes * clock::MINUTE_SECONDS).await?;
    let line = format!("The clock moved {} to {}.", span_text(body.minutes), when_text(seconds));
    add_feed(&mut *tx, id, "clock", &line).await?;
    tx.commit().await?;
    Ok(Json(when_json(seconds)))
}

/// Description: Sets the clock to a day and a time, forward or back.
/// Inputs: the shared state, the Keeper's key, the campaign id, and the day and time.
/// Outputs: the new day and time.
async fn set_clock(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
    AppJson(body): AppJson<SetClock>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    if !(1..=clock::LAST_DAY).contains(&body.day) {
        return Err(AppError::bad_request("the day must be from 1 to 9999"));
    }
    let minute = clock::parse_time(&body.time)
        .ok_or_else(|| AppError::bad_request("the time must be on the 24-hour clock, such as 17:45"))?;
    let mut tx = state.pool.begin().await?;
    load_clock(&mut tx, id, true).await?;
    let seconds = store_time(&mut tx, id, clock::world_seconds(body.day, i64::from(minute))).await?;
    let line = format!("The clock was set to {}.", when_text(seconds));
    add_feed(&mut *tx, id, "clock", &line).await?;
    tx.commit().await?;
    Ok(Json(when_json(seconds)))
}

/// Description: Changes the campaign's clock settings.
/// Inputs: the shared state, the Keeper's key, the campaign id, and the settings to change.
/// Outputs: the clock as the Keeper's screen receives it.
async fn put_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
    AppJson(body): AppJson<SettingsBody>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let mut tx = state.pool.begin().await?;
    load_clock(&mut tx, id, true).await?;
    sqlx::query("UPDATE table_clocks SET on_phones = COALESCE($2, on_phones) WHERE campaign_id = $1")
        .bind(id)
        .bind(body.on_phones)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(keeper_clock(&state.pool, id).await?))
}

/// Description: Dismisses a timed event, or lists a done event again.
/// Inputs: the shared state, the Keeper's key, the campaign id, and the event's key and action.
/// Outputs: the clock as the Keeper's screen receives it.
async fn change_event(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
    AppJson(body): AppJson<EventBody>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let mut tx = state.pool.begin().await?;
    load_clock(&mut tx, id, true).await?;
    let graph: Option<Value> = sqlx::query("SELECT story_graph FROM table_campaigns WHERE id = $1")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?
        .try_get("story_graph")?;
    let graph = graph.unwrap_or(Value::Null);
    let event = find_event(&graph, &body.key)?;
    let line = match body.action.as_str() {
        "dismiss" => {
            mark_event(&mut tx, id, &body.key, "dismissed").await?;
            format!("The timed event was dismissed: {}.", event_text(event))
        }
        "restore" => {
            sqlx::query("DELETE FROM table_timed_events_done WHERE campaign_id = $1 AND event_key = $2")
                .bind(id)
                .bind(&body.key)
                .execute(&mut *tx)
                .await?;
            format!("The timed event is waiting again: {}.", event_text(event))
        }
        _ => return Err(AppError::bad_request("action must be dismiss or restore")),
    };
    add_feed(&mut *tx, id, "clock", &line).await?;
    tx.commit().await?;
    Ok(Json(keeper_clock(&state.pool, id).await?))
}

/// Description: Lists the story's timed events for the Keeper's screen, soonest first.
/// Inputs:
/// - `conn`: a database connection.
/// - `campaign_id`: the campaign.
/// - `now`: the clock's seconds.
/// Outputs: the events. Each has a state, which is `due`, `coming`, `gone` or `dismissed`, and
/// the minutes until it, which are negative once its time has passed.
async fn events_json(conn: &mut PgConnection, campaign_id: Uuid, now: i64) -> AppResult<Vec<Value>> {
    let events: Option<Value> =
        sqlx::query("SELECT story_graph->'timedEvents' AS events FROM table_campaigns WHERE id = $1")
            .bind(campaign_id)
            .fetch_one(&mut *conn)
            .await?
            .try_get("events")?;
    let Some(Value::Array(mut events)) = events else {
        return Ok(Vec::new());
    };
    let mut done: BTreeMap<String, String> = BTreeMap::new();
    let rows = sqlx::query("SELECT event_key, how FROM table_timed_events_done WHERE campaign_id = $1")
        .bind(campaign_id)
        .fetch_all(&mut *conn)
        .await?;
    for row in rows {
        done.insert(row.try_get("event_key")?, row.try_get("how")?);
    }

    let at = |event: &Value| {
        clock::world_seconds(event["day"].as_i64().unwrap_or(1), event["minute"].as_i64().unwrap_or(0))
    };
    events.sort_by_key(at);
    for event in &mut events {
        let left = at(event) - now;
        let state = match event["key"].as_str().and_then(|key| done.get(key)) {
            Some(how) => how.as_str(),
            None if left <= 0 => "due",
            None => "coming",
        };
        event["state"] = json!(state);
        event["inMinutes"] = json!(left.div_euclid(clock::MINUTE_SECONDS));
    }
    Ok(events)
}

/// Description: Remembers that a timed event is done.
/// Inputs:
/// - `conn`: an open transaction.
/// - `campaign_id`: the campaign.
/// - `key`: the event's key.
/// - `how`: `gone` when the table went to its node, or `dismissed`.
/// Outputs: nothing on success.
async fn mark_event(conn: &mut PgConnection, campaign_id: Uuid, key: &str, how: &str) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO table_timed_events_done (campaign_id, event_key, how) VALUES ($1, $2, $3) \
         ON CONFLICT (campaign_id, event_key) DO UPDATE SET how = EXCLUDED.how, done_at = now()",
    )
    .bind(campaign_id)
    .bind(key)
    .bind(how)
    .execute(conn)
    .await?;
    Ok(())
}

/// Description: Finds a timed event in a compiled story.
/// Inputs:
/// - `graph`: the story graph as stored.
/// - `key`: the event's key.
/// Outputs: the event, or an error when the story has none with that key.
fn find_event<'a>(graph: &'a Value, key: &str) -> AppResult<&'a Value> {
    list(graph, "timedEvents")
        .iter()
        .find(|event| event["key"] == key)
        .ok_or_else(|| AppError::bad_request("the story has no timed event with that key"))
}

/// Description: Names a timed event for the feed.
/// Inputs:
/// - `event`: the event as stored in the story graph.
/// Outputs: text such as `The causeway floods (18:00 on day 1)`.
fn event_text(event: &Value) -> String {
    format!(
        "{} ({} on day {})",
        event["label"].as_str().unwrap_or(""),
        event["time"].as_str().unwrap_or(""),
        event["day"]
    )
}

/// Description: Reads a list out of a stored story graph.
/// Inputs:
/// - `value`: the graph, or a part of it.
/// - `field`: the list's name.
/// Outputs: the list's items. It is empty when the graph has no such list, as in a graph stored
/// by a server that did not know the field.
fn list<'a>(value: &'a Value, field: &str) -> &'a [Value] {
    value[field].as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// Description: Reads a campaign's clock row, and makes it with the defaults when there is none.
/// Inputs:
/// - `conn`: a connection, or an open transaction.
/// - `campaign_id`: the campaign.
/// - `lock`: true to hold the row until the transaction ends.
/// Outputs: the row, or a not-found error when the campaign does not exist.
/// Constraints: every change to the clock locks this row first, so that two changes made at the
/// same moment follow one another.
async fn load_clock(conn: &mut PgConnection, campaign_id: Uuid, lock: bool) -> AppResult<ClockRow> {
    let sql = format!(
        "SELECT * FROM table_clocks WHERE campaign_id = $1{}",
        if lock { " FOR UPDATE" } else { "" }
    );
    let row = match sqlx::query(&sql).bind(campaign_id).fetch_optional(&mut *conn).await? {
        Some(row) => row,
        None => {
            sqlx::query("INSERT INTO table_clocks (campaign_id) VALUES ($1) ON CONFLICT DO NOTHING")
                .bind(campaign_id)
                .execute(&mut *conn)
                .await
                .map_err(not_found_on_missing_campaign(campaign_id))?;
            sqlx::query(&sql).bind(campaign_id).fetch_one(&mut *conn).await?
        }
    };
    Ok(ClockRow {
        world_seconds: row.try_get("world_seconds")?,
        on_phones: row.try_get("on_phones")?,
    })
}

/// Description: Stores a new time on a campaign's clock.
/// Inputs:
/// - `conn`: an open transaction that holds the clock's row.
/// - `campaign_id`: the campaign.
/// - `seconds`: the seconds since midnight at the start of day 1.
/// Outputs: the seconds that were stored.
async fn store_time(conn: &mut PgConnection, campaign_id: Uuid, seconds: i64) -> AppResult<i64> {
    sqlx::query("UPDATE table_clocks SET world_seconds = $2 WHERE campaign_id = $1")
        .bind(campaign_id)
        .bind(seconds)
        .execute(conn)
        .await?;
    Ok(seconds)
}

/// Description: Gives a moment on the clock as JSON.
/// Inputs:
/// - `seconds`: the seconds since midnight at the start of day 1.
/// Outputs: the day and the time.
fn when_json(seconds: i64) -> Value {
    let now = game_time(seconds);
    json!({ "day": now.day, "time": time_text(now.minute) })
}

/// Description: Writes a moment on the clock for the feed.
/// Inputs:
/// - `seconds`: the seconds since midnight at the start of day 1.
/// Outputs: text such as `17:45 on day 1`.
fn when_text(seconds: i64) -> String {
    let now = game_time(seconds);
    format!("{} on day {}", time_text(now.minute), now.day)
}

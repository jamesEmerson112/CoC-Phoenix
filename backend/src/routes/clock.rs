//! The game clock's endpoints: moving a campaign's clock, the story's timed events, the action
//! timeline of an encounter, and what the two screens show of them.
//! Every route here needs the Keeper's key.
//!
//! APIs:
//! - `router`: every clock route under `/table`
//! - `keeper_clock`: the clock as the Keeper's screen receives it
//! - `phone_clock`: the clock as a phone receives it
//! - `keeper_encounter`: the encounter as the Keeper's screen receives it
//! - `phone_encounter`: the encounter as one phone receives it, without what is hidden
//! - `Via`, `before_move`: the time cost or the timed event behind a move to another node

use super::table::{add_feed, not_found_on_missing_campaign, require_keeper, sheet_value};
use crate::clock::{self, game_time, seconds_text, span_text, time_text, Actor, EncounterClock, Reading};
use crate::error::{AppError, AppResult};
use crate::extract::{AppJson, AppPath};
use crate::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::{patch, post, put};
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool, Row};
use std::collections::BTreeMap;
use uuid::Uuid;

/// Description: The most minutes one request can move the clock. It is one week.
const MAX_ADVANCE_MINUTES: i64 = 10_080;

/// Description: The highest speed an actor can have.
const MAX_SPEED: i32 = 1000;

/// Description: The longest delay one request can give an actor, in seconds.
const MAX_DELAY_SECONDS: f64 = 600.0;

/// Description: How far ahead a phone is told that the clock will stop, in real milliseconds. It
/// covers one poll, so that the phone's own count does not run past the stop.
const PHONE_STOP_MS: f64 = 3000.0;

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
/// - `action_k`: the constant that an actor's speed divides, which gives the seconds between its
///   actions.
/// - `slow_factor`: how many intervals a slow action costs.
/// - `delay_seconds`: the delay the Keeper's screen offers.
/// - `default_speed`: the speed the Keeper's screen offers for a new actor. It is also the speed
///   of an investigator whose sheet has no Dexterity.
/// - `phone_actors`: how many of the next actors a phone lists.
/// - `run_rate`: how many encounter seconds pass in one real second.
/// - `pause_on_due`: whether the encounter's clock stops when an action comes due.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsBody {
    on_phones: Option<bool>,
    action_k: Option<i32>,
    slow_factor: Option<f64>,
    delay_seconds: Option<f64>,
    default_speed: Option<i32>,
    phone_actors: Option<i32>,
    run_rate: Option<f64>,
    pause_on_due: Option<bool>,
}

/// Description: The body of a request to add an actor to the encounter.
/// Fields:
/// - `investigator_id`: an investigator at the table, or nothing for an actor the Keeper types.
/// - `name`: the typed actor's name.
/// - `speed`: the actor's speed. An investigator's comes from the sheet when it is left out.
/// - `hidden`: whether the phones must not learn who it is. It is true for a typed actor and
///   false for an investigator when it is left out.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewActor {
    investigator_id: Option<Uuid>,
    #[serde(default)]
    name: String,
    speed: Option<i32>,
    hidden: Option<bool>,
}

/// Description: The body of a request to change an actor. A field that is left out keeps its
/// value.
/// Fields:
/// - `speed`: the new speed.
/// - `hidden`: whether the phones must not learn who it is.
#[derive(Debug, Deserialize)]
struct ActorChange {
    speed: Option<i32>,
    hidden: Option<bool>,
}

/// Description: The body of a request that says an actor's action was played out.
/// Fields:
/// - `slow`: true for a slow action, which costs more than one interval.
#[derive(Debug, Deserialize)]
struct Done {
    #[serde(default)]
    slow: bool,
}

/// Description: The body of a request to push an actor's next action back.
/// Fields:
/// - `seconds`: how far, in encounter seconds.
#[derive(Debug, Deserialize)]
struct Delay {
    seconds: f64,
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
/// - `on_phones`, `action_k`, `slow_factor`, `delay_seconds`, `default_speed`, `phone_actors`,
///   `run_rate`, `pause_on_due`: the campaign's settings, as `SettingsBody` describes them.
struct ClockRow {
    world_seconds: i64,
    on_phones: bool,
    action_k: i32,
    slow_factor: f64,
    delay_seconds: f64,
    default_speed: i32,
    phone_actors: i32,
    run_rate: f64,
    pause_on_due: bool,
}

/// Description: The campaign's open encounter.
/// Fields:
/// - `id`: the encounter's id.
/// - `clock`: its clock as stored.
/// - `actors`: its actors, in the order they act.
struct Encounter {
    id: Uuid,
    clock: EncounterClock,
    actors: Vec<Actor>,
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
        .route("/campaigns/:id/encounter", post(start_encounter).delete(end_encounter))
        .route("/campaigns/:id/encounter/next", post(next_action))
        .route("/campaigns/:id/encounter/run", post(run))
        .route("/campaigns/:id/encounter/pause", post(pause))
        .route("/campaigns/:id/encounter/actors", post(add_actor))
        .route(
            "/campaigns/:id/encounter/actors/:actor",
            patch(change_actor).delete(remove_actor),
        )
        .route("/campaigns/:id/encounter/actors/:actor/done", post(action_done))
        .route("/campaigns/:id/encounter/actors/:actor/delay", post(delay_actor))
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
    reply["actionK"] = json!(row.action_k);
    reply["slowFactor"] = json!(row.slow_factor);
    reply["delaySeconds"] = json!(row.delay_seconds);
    reply["defaultSpeed"] = json!(row.default_speed);
    reply["phoneActors"] = json!(row.phone_actors);
    reply["runRate"] = json!(row.run_rate);
    reply["pauseOnDue"] = json!(row.pause_on_due);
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

/// Description: Gives the Keeper's screen the open encounter with every actor.
/// Inputs:
/// - `pool`: the database pool.
/// - `campaign_id`: the campaign.
/// Outputs: the encounter as JSON, or null when none is open. It lists the investigators who are
/// at the table and not in the encounter as `waiting`.
pub async fn keeper_encounter(pool: &PgPool, campaign_id: Uuid) -> AppResult<Value> {
    let mut conn = pool.acquire().await?;
    let row = load_clock(&mut conn, campaign_id, false).await?;
    let Some(encounter) = load_encounter(&mut conn, campaign_id, &row).await? else {
        return Ok(Value::Null);
    };
    let reading = encounter.clock.read(clock::first_due(&encounter.actors), Utc::now());
    let actors: Vec<Value> = encounter
        .actors
        .iter()
        .map(|actor| {
            json!({
                "id": actor.id,
                "investigatorId": actor.investigator_id,
                "name": actor.name,
                "speed": actor.speed,
                "intervalMs": clock::interval_ms(row.action_k, actor.speed),
                "nextMs": actor.next_ms,
                "due": actor.next_ms <= reading.now_ms,
                "actions": actor.actions,
                "hidden": actor.hidden,
            })
        })
        .collect();

    let mut waiting = Vec::new();
    let seated = sqlx::query("SELECT id, name FROM table_investigators WHERE campaign_id = $1 ORDER BY joined_at")
        .bind(campaign_id)
        .fetch_all(&mut *conn)
        .await?;
    for seat in seated {
        let id: Uuid = seat.try_get("id")?;
        if !encounter.actors.iter().any(|actor| actor.investigator_id == Some(id)) {
            waiting.push(json!({ "investigatorId": id, "name": seat.try_get::<String, _>("name")? }));
        }
    }
    Ok(json!({
        "id": encounter.id,
        "nowMs": reading.now_ms,
        "running": reading.running,
        "runningSince": encounter.clock.running_since,
        "actors": actors,
        "waiting": waiting,
    }))
}

/// Description: Gives one phone the open encounter: the clock, its own investigator's next action,
/// and the next few actors in order.
/// Inputs:
/// - `pool`: the database pool.
/// - `campaign_id`: the campaign.
/// - `investigator_id`: the investigator this phone plays.
/// Outputs: the encounter as JSON, or null when none is open.
/// Constraints: a hidden actor is sent as `???` with no speed, no time and no id. Its place in the
/// order and whether it is due are all that a phone learns of it.
pub async fn phone_encounter(pool: &PgPool, campaign_id: Uuid, investigator_id: Uuid) -> AppResult<Value> {
    let mut conn = pool.acquire().await?;
    let row = load_clock(&mut conn, campaign_id, false).await?;
    let Some(encounter) = load_encounter(&mut conn, campaign_id, &row).await? else {
        return Ok(Value::Null);
    };
    let first_due = clock::first_due(&encounter.actors);
    let reading = encounter.clock.read(first_due, Utc::now());
    let is_me = |actor: &Actor| actor.investigator_id == Some(investigator_id);
    let next: Vec<Value> = encounter
        .actors
        .iter()
        .take(usize::try_from(row.phone_actors).unwrap_or(0))
        .map(|actor| {
            let due = actor.next_ms <= reading.now_ms;
            if actor.hidden && !is_me(actor) {
                return json!({ "name": "???", "me": false, "speed": null, "nextMs": null, "due": due });
            }
            json!({
                "name": actor.name,
                "me": is_me(actor),
                "speed": actor.speed,
                "nextMs": actor.next_ms,
                "due": due,
            })
        })
        .collect();
    let mine = encounter
        .actors
        .iter()
        .find(|actor| is_me(actor))
        .map(|actor| json!({ "nextMs": actor.next_ms, "due": actor.next_ms <= reading.now_ms }));
    let stop = first_due
        .filter(|_| reading.running && row.pause_on_due)
        .filter(|due| ((due - reading.now_ms) as f64) <= PHONE_STOP_MS * row.run_rate);

    Ok(json!({
        "id": encounter.id,
        "nowMs": reading.now_ms,
        "running": reading.running,
        "runningSince": encounter.clock.running_since,
        "rate": row.run_rate,
        "stopsAtMs": stop,
        "mine": mine,
        "next": next,
    }))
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
/// Constraints: an open encounter's time is stored first, so that a new rate counts from now. A
/// new constant counts from each actor's next completed action.
async fn put_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
    AppJson(body): AppJson<SettingsBody>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let refusals = [
        (body.action_k.is_some_and(|k| !(1..=100_000).contains(&k)), "actionK must be from 1 to 100000"),
        (body.slow_factor.is_some_and(|f| !(1.0..=10.0).contains(&f)), "slowFactor must be from 1 to 10"),
        (
            body.delay_seconds.is_some_and(|s| !(0.1..=MAX_DELAY_SECONDS).contains(&s)),
            "delaySeconds must be from 0.1 to 600",
        ),
        (
            body.default_speed.is_some_and(|s| !(1..=MAX_SPEED).contains(&s)),
            "defaultSpeed must be from 1 to 1000",
        ),
        (body.phone_actors.is_some_and(|n| !(0..=12).contains(&n)), "phoneActors must be from 0 to 12"),
        (body.run_rate.is_some_and(|r| !(0.1..=20.0).contains(&r)), "runRate must be from 0.1 to 20"),
    ];
    if let Some((_, message)) = refusals.iter().find(|(refused, _)| *refused) {
        return Err(AppError::bad_request(*message));
    }
    let mut tx = state.pool.begin().await?;
    let row = load_clock(&mut tx, id, true).await?;
    if let Some(encounter) = load_encounter(&mut tx, id, &row).await? {
        settle(&mut tx, &encounter).await?;
    }
    sqlx::query(
        "UPDATE table_clocks SET \
           on_phones = COALESCE($2, on_phones), action_k = COALESCE($3, action_k), \
           slow_factor = COALESCE($4, slow_factor), delay_seconds = COALESCE($5, delay_seconds), \
           default_speed = COALESCE($6, default_speed), phone_actors = COALESCE($7, phone_actors), \
           run_rate = COALESCE($8, run_rate), pause_on_due = COALESCE($9, pause_on_due) \
         WHERE campaign_id = $1",
    )
    .bind(id)
    .bind(body.on_phones)
    .bind(body.action_k)
    .bind(body.slow_factor)
    .bind(body.delay_seconds)
    .bind(body.default_speed)
    .bind(body.phone_actors)
    .bind(body.run_rate)
    .bind(body.pause_on_due)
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

/// Description: Starts an encounter with every investigator at the table. Its clock stands at zero,
/// and each actor's first action comes due one interval after that.
/// Inputs: the shared state, the Keeper's key and the campaign id.
/// Outputs: the encounter as the Keeper's screen receives it.
/// Constraints: a campaign has one open encounter at a time.
async fn start_encounter(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let mut tx = state.pool.begin().await?;
    let row = load_clock(&mut tx, id, true).await?;
    if load_encounter(&mut tx, id, &row).await?.is_some() {
        return Err(AppError::Conflict("an encounter is already open".to_string()));
    }
    let encounter_id = Uuid::new_v4();
    sqlx::query("INSERT INTO table_encounters (id, campaign_id) VALUES ($1, $2)")
        .bind(encounter_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let seats = sqlx::query("SELECT id, name, sheet FROM table_investigators WHERE campaign_id = $1")
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
    for seat in seats {
        let actor = seat_actor(&seat, &row, 0)?;
        store_new_actor(&mut tx, encounter_id, &actor).await?;
    }
    add_feed(&mut *tx, id, "encounter", "An encounter started.").await?;
    tx.commit().await?;
    Ok(Json(keeper_encounter(&state.pool, id).await?))
}

/// Description: Ends the encounter and adds its whole minutes to the game clock.
/// Inputs: the shared state, the Keeper's key and the campaign id.
/// Outputs: how long the encounter lasted, the minutes added, and the game clock's day and time.
async fn end_encounter(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let mut tx = state.pool.begin().await?;
    let (row, encounter, reading) = open_encounter(&mut tx, id).await?;
    sqlx::query("UPDATE table_encounters SET running_since = NULL, ended_at = now() WHERE id = $1")
        .bind(encounter.id)
        .execute(&mut *tx)
        .await?;

    let minutes = clock::whole_minutes(reading.now_ms);
    let mut seconds = row.world_seconds;
    let mut line = format!("The encounter ended after {} seconds.", seconds_text(reading.now_ms));
    if minutes > 0 {
        seconds = store_time(&mut tx, id, seconds + minutes * clock::MINUTE_SECONDS).await?;
        line.push_str(&format!(" The clock moved {} to {}.", span_text(minutes), when_text(seconds)));
    }
    add_feed(&mut *tx, id, "encounter", &line).await?;
    tx.commit().await?;
    Ok(Json(json!({ "elapsedMs": reading.now_ms, "minutesAdded": minutes, "clock": when_json(seconds) })))
}

/// Description: Jumps the encounter's clock to the next action and leaves it standing there.
/// Inputs: the shared state, the Keeper's key and the campaign id.
/// Outputs: the encounter as the Keeper's screen receives it.
/// Constraints: it is refused while an action is due, so that no action is skipped.
async fn next_action(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let mut tx = state.pool.begin().await?;
    let (_, encounter, reading) = open_encounter(&mut tx, id).await?;
    refuse_while_due(&encounter, reading)?;
    let next = clock::first_due(&encounter.actors)
        .ok_or_else(|| AppError::Conflict("the encounter has no actors".to_string()))?;
    store_encounter_clock(&mut tx, encounter.id, next, false).await?;
    tx.commit().await?;
    Ok(Json(keeper_encounter(&state.pool, id).await?))
}

/// Description: Makes the encounter's clock run in real time.
/// Inputs: the shared state, the Keeper's key and the campaign id.
/// Outputs: the encounter as the Keeper's screen receives it.
/// Constraints: while the clock stops at due actions, it is refused as long as one is due.
async fn run(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let mut tx = state.pool.begin().await?;
    let (row, encounter, reading) = open_encounter(&mut tx, id).await?;
    if row.pause_on_due {
        refuse_while_due(&encounter, reading)?;
    }
    store_encounter_clock(&mut tx, encounter.id, reading.now_ms, true).await?;
    tx.commit().await?;
    Ok(Json(keeper_encounter(&state.pool, id).await?))
}

/// Description: Stops the encounter's clock.
/// Inputs: the shared state, the Keeper's key and the campaign id.
/// Outputs: the encounter as the Keeper's screen receives it.
async fn pause(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let mut tx = state.pool.begin().await?;
    let (_, encounter, reading) = open_encounter(&mut tx, id).await?;
    store_encounter_clock(&mut tx, encounter.id, reading.now_ms, false).await?;
    tx.commit().await?;
    Ok(Json(keeper_encounter(&state.pool, id).await?))
}

/// Description: Adds an actor to the encounter: one the Keeper types, or an investigator who is at
/// the table and not in the encounter. Its first action comes due one interval from now.
/// Inputs: the shared state, the Keeper's key, the campaign id, and the actor.
/// Outputs: the encounter as the Keeper's screen receives it.
async fn add_actor(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
    AppJson(body): AppJson<NewActor>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    check_speed(body.speed)?;
    let mut tx = state.pool.begin().await?;
    let (row, encounter, reading) = open_encounter(&mut tx, id).await?;
    let mut actor = match body.investigator_id {
        Some(investigator_id) => {
            if encounter.actors.iter().any(|a| a.investigator_id == Some(investigator_id)) {
                return Err(AppError::Conflict("that investigator is in the encounter already".to_string()));
            }
            let seat = sqlx::query("SELECT id, name, sheet FROM table_investigators WHERE id = $1 AND campaign_id = $2")
                .bind(investigator_id)
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| AppError::NotFound(format!("investigator {investigator_id}")))?;
            seat_actor(&seat, &row, reading.now_ms)?
        }
        None => {
            let name = body.name.trim();
            if name.is_empty() || name.chars().count() > 80 {
                return Err(AppError::bad_request("an actor needs a name of at most 80 characters"));
            }
            Actor {
                id: Uuid::new_v4(),
                investigator_id: None,
                name: name.to_string(),
                speed: row.default_speed,
                next_ms: 0,
                actions: 0,
                hidden: true,
            }
        }
    };
    actor.speed = body.speed.unwrap_or(actor.speed);
    actor.hidden = body.hidden.unwrap_or(actor.hidden);
    actor.next_ms = reading.now_ms + clock::interval_ms(row.action_k, actor.speed);
    store_new_actor(&mut tx, encounter.id, &actor).await?;
    let line = format!("{} entered the encounter with speed {}.", actor.name, actor.speed);
    add_feed(&mut *tx, id, "encounter", &line).await?;
    tx.commit().await?;
    Ok(Json(keeper_encounter(&state.pool, id).await?))
}

/// Description: Changes an actor's speed, or whether the phones may learn who it is.
/// Inputs: the shared state, the Keeper's key, the campaign id, the actor id, and the change.
/// Outputs: the encounter as the Keeper's screen receives it.
async fn change_actor(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath((id, actor_id)): AppPath<(Uuid, Uuid)>,
    AppJson(body): AppJson<ActorChange>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    check_speed(body.speed)?;
    let mut tx = state.pool.begin().await?;
    let (_, encounter, reading) = open_encounter(&mut tx, id).await?;
    let mut actor = find_actor(&encounter, actor_id)?.clone();
    actor.hidden = body.hidden.unwrap_or(actor.hidden);
    if let Some(speed) = body.speed.filter(|speed| *speed != actor.speed) {
        actor.next_ms = clock::rescaled_next(actor.next_ms, reading.now_ms, actor.speed, speed);
        actor.speed = speed;
        let line = format!("{}'s speed is now {speed}.", actor.name);
        add_feed(&mut *tx, id, "encounter", &line).await?;
    }
    store_actor(&mut tx, &actor).await?;
    tx.commit().await?;
    Ok(Json(keeper_encounter(&state.pool, id).await?))
}

/// Description: Takes an actor out of the encounter.
/// Inputs: the shared state, the Keeper's key, the campaign id and the actor id.
/// Outputs: the encounter as the Keeper's screen receives it.
async fn remove_actor(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath((id, actor_id)): AppPath<(Uuid, Uuid)>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let mut tx = state.pool.begin().await?;
    let (_, encounter, _) = open_encounter(&mut tx, id).await?;
    let actor = find_actor(&encounter, actor_id)?;
    sqlx::query("DELETE FROM table_encounter_actors WHERE id = $1")
        .bind(actor.id)
        .execute(&mut *tx)
        .await?;
    add_feed(&mut *tx, id, "encounter", &format!("{} left the encounter.", actor.name)).await?;
    tx.commit().await?;
    Ok(Json(keeper_encounter(&state.pool, id).await?))
}

/// Description: Records that a due action was played out, and schedules the actor's next one from
/// this moment.
/// Inputs: the shared state, the Keeper's key, the campaign id, the actor id, and whether the
/// action was a slow one.
/// Outputs: the encounter as the Keeper's screen receives it.
/// Constraints: it is refused for an actor whose action is not due, so that a second click does
/// not cost the actor another action.
async fn action_done(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath((id, actor_id)): AppPath<(Uuid, Uuid)>,
    AppJson(body): AppJson<Done>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let mut tx = state.pool.begin().await?;
    let (row, encounter, reading) = open_encounter(&mut tx, id).await?;
    let mut actor = find_actor(&encounter, actor_id)?.clone();
    if actor.next_ms > reading.now_ms {
        return Err(AppError::Conflict(format!("{}'s action is not due yet", actor.name)));
    }
    let interval = clock::interval_ms(row.action_k, actor.speed);
    let cost = if body.slow { (interval as f64 * row.slow_factor).round() as i64 } else { interval };
    actor.next_ms = reading.now_ms + cost;
    actor.actions += 1;
    store_actor(&mut tx, &actor).await?;
    let line = format!(
        "{} {} at {} seconds and acts next at {} seconds.",
        actor.name,
        if body.slow { "took a slow action" } else { "acted" },
        seconds_text(reading.now_ms),
        seconds_text(actor.next_ms)
    );
    add_feed(&mut *tx, id, "encounter", &line).await?;
    tx.commit().await?;
    Ok(Json(keeper_encounter(&state.pool, id).await?))
}

/// Description: Pushes an actor's next action back by a number of seconds.
/// Inputs: the shared state, the Keeper's key, the campaign id, the actor id and the seconds.
/// Outputs: the encounter as the Keeper's screen receives it.
async fn delay_actor(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath((id, actor_id)): AppPath<(Uuid, Uuid)>,
    AppJson(body): AppJson<Delay>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    if !(0.1..=MAX_DELAY_SECONDS).contains(&body.seconds) {
        return Err(AppError::bad_request("a delay must be from 0.1 to 600 seconds"));
    }
    let mut tx = state.pool.begin().await?;
    let (_, encounter, reading) = open_encounter(&mut tx, id).await?;
    let mut actor = find_actor(&encounter, actor_id)?.clone();
    let delay = (body.seconds * 1000.0).round() as i64;
    actor.next_ms = clock::delayed_next(actor.next_ms, reading.now_ms, delay);
    store_actor(&mut tx, &actor).await?;
    let line = format!("{} was delayed and acts next at {} seconds.", actor.name, seconds_text(actor.next_ms));
    add_feed(&mut *tx, id, "encounter", &line).await?;
    tx.commit().await?;
    Ok(Json(keeper_encounter(&state.pool, id).await?))
}

/// Description: Opens the campaign's encounter for a change. It locks the campaign's clock, works
/// out the encounter's time, and stores that time as the one to count on from.
/// Inputs:
/// - `conn`: an open transaction.
/// - `campaign_id`: the campaign.
/// Outputs: the campaign's settings, the encounter, and what its clock shows. It is a conflict
/// error when no encounter is open.
/// Constraints: every change to an encounter or its actors goes through here, because a change to
/// an actor moves the time at which the clock would have stopped.
async fn open_encounter(conn: &mut PgConnection, campaign_id: Uuid) -> AppResult<(ClockRow, Encounter, Reading)> {
    let row = load_clock(conn, campaign_id, true).await?;
    let encounter = load_encounter(conn, campaign_id, &row)
        .await?
        .ok_or_else(|| AppError::Conflict("no encounter is open".to_string()))?;
    let reading = settle(conn, &encounter).await?;
    Ok((row, encounter, reading))
}

/// Description: Reads the encounter's clock and stores the time it shows.
/// Inputs:
/// - `conn`: an open transaction that holds the campaign's clock.
/// - `encounter`: the encounter as loaded.
/// Outputs: what the clock shows.
async fn settle(conn: &mut PgConnection, encounter: &Encounter) -> AppResult<Reading> {
    let reading = encounter.clock.read(clock::first_due(&encounter.actors), Utc::now());
    store_encounter_clock(conn, encounter.id, reading.now_ms, reading.running).await?;
    Ok(reading)
}

/// Description: Stores an encounter's time, and whether it runs on from this moment.
/// Inputs:
/// - `conn`: an open transaction.
/// - `encounter_id`: the encounter.
/// - `now_ms`: the time its clock shows, in milliseconds.
/// - `running`: true to let it run from now.
/// Outputs: nothing on success.
async fn store_encounter_clock(
    conn: &mut PgConnection,
    encounter_id: Uuid,
    now_ms: i64,
    running: bool,
) -> AppResult<()> {
    sqlx::query("UPDATE table_encounters SET base_ms = $2, running_since = $3 WHERE id = $1")
        .bind(encounter_id)
        .bind(now_ms)
        .bind(running.then(Utc::now))
        .execute(conn)
        .await?;
    Ok(())
}

/// Description: Loads the campaign's open encounter.
/// Inputs:
/// - `conn`: a database connection.
/// - `campaign_id`: the campaign.
/// - `row`: the campaign's settings, which hold the clock's rate and its switch.
/// Outputs: the encounter with its actors in the order they act, or `None` when none is open.
async fn load_encounter(conn: &mut PgConnection, campaign_id: Uuid, row: &ClockRow) -> AppResult<Option<Encounter>> {
    let found = sqlx::query(
        "SELECT id, base_ms, running_since FROM table_encounters WHERE campaign_id = $1 AND ended_at IS NULL",
    )
    .bind(campaign_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(found) = found else {
        return Ok(None);
    };
    let id: Uuid = found.try_get("id")?;

    let actor_rows = sqlx::query(
        "SELECT id, investigator_id, name, speed, next_ms, actions, hidden \
         FROM table_encounter_actors WHERE encounter_id = $1 ORDER BY added_at, id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    let mut actors = Vec::new();
    for actor in actor_rows {
        actors.push(Actor {
            id: actor.try_get("id")?,
            investigator_id: actor.try_get("investigator_id")?,
            name: actor.try_get("name")?,
            speed: actor.try_get("speed")?,
            next_ms: actor.try_get("next_ms")?,
            actions: actor.try_get("actions")?,
            hidden: actor.try_get("hidden")?,
        });
    }
    clock::sort_actors(&mut actors);

    let clock = EncounterClock {
        base_ms: found.try_get("base_ms")?,
        running_since: found.try_get("running_since")?,
        rate: row.run_rate,
        pause_on_due: row.pause_on_due,
    };
    Ok(Some(Encounter { id, clock, actors }))
}

/// Description: Makes the actor for an investigator at the table.
/// Inputs:
/// - `seat`: the investigator's id, name and frozen sheet.
/// - `row`: the campaign's settings.
/// - `now_ms`: what the encounter's clock shows.
/// Outputs: the actor. Its speed is the sheet's Dexterity, or the default speed when the sheet
/// has none, and the phones may see it.
fn seat_actor(seat: &sqlx::postgres::PgRow, row: &ClockRow, now_ms: i64) -> AppResult<Actor> {
    let sheet: Value = seat.try_get("sheet")?;
    let speed = sheet_value(&sheet, "dex")
        .map(|(_, dexterity)| dexterity)
        .filter(|dexterity| *dexterity > 0)
        .unwrap_or(row.default_speed);
    Ok(Actor {
        id: Uuid::new_v4(),
        investigator_id: Some(seat.try_get("id")?),
        name: seat.try_get("name")?,
        speed,
        next_ms: now_ms + clock::interval_ms(row.action_k, speed),
        actions: 0,
        hidden: false,
    })
}

/// Description: Stores a new actor.
/// Inputs:
/// - `conn`: an open transaction.
/// - `encounter_id`: the encounter it joins.
/// - `actor`: the actor.
/// Outputs: nothing on success.
async fn store_new_actor(conn: &mut PgConnection, encounter_id: Uuid, actor: &Actor) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO table_encounter_actors (id, encounter_id, investigator_id, name, speed, next_ms, hidden) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(actor.id)
    .bind(encounter_id)
    .bind(actor.investigator_id)
    .bind(&actor.name)
    .bind(actor.speed)
    .bind(actor.next_ms)
    .bind(actor.hidden)
    .execute(conn)
    .await?;
    Ok(())
}

/// Description: Stores what can change about an actor.
/// Inputs:
/// - `conn`: an open transaction.
/// - `actor`: the actor with its new values.
/// Outputs: nothing on success.
async fn store_actor(conn: &mut PgConnection, actor: &Actor) -> AppResult<()> {
    sqlx::query("UPDATE table_encounter_actors SET speed = $2, next_ms = $3, actions = $4, hidden = $5 WHERE id = $1")
        .bind(actor.id)
        .bind(actor.speed)
        .bind(actor.next_ms)
        .bind(actor.actions)
        .bind(actor.hidden)
        .execute(conn)
        .await?;
    Ok(())
}

/// Description: Finds an actor of the encounter.
/// Inputs:
/// - `encounter`: the open encounter.
/// - `actor_id`: the actor's id.
/// Outputs: the actor, or a not-found error.
fn find_actor(encounter: &Encounter, actor_id: Uuid) -> AppResult<&Actor> {
    encounter
        .actors
        .iter()
        .find(|actor| actor.id == actor_id)
        .ok_or_else(|| AppError::NotFound(format!("actor {actor_id}")))
}

/// Description: Refuses to move the encounter's clock on while an action is due.
/// Inputs:
/// - `encounter`: the open encounter.
/// - `reading`: what its clock shows.
/// Outputs: nothing when no action is due, or a conflict error that names the actor.
fn refuse_while_due(encounter: &Encounter, reading: Reading) -> AppResult<()> {
    match encounter.actors.iter().find(|actor| actor.next_ms <= reading.now_ms) {
        Some(actor) => Err(AppError::Conflict(format!(
            "{}'s action is due. Press DONE, SLOW ACTION or DELAY first",
            actor.name
        ))),
        None => Ok(()),
    }
}

/// Description: Refuses a speed outside the range.
/// Inputs:
/// - `speed`: the speed a request named, or nothing.
/// Outputs: nothing on success, or a bad-request error.
fn check_speed(speed: Option<i32>) -> AppResult<()> {
    match speed {
        Some(speed) if !(1..=MAX_SPEED).contains(&speed) => {
            Err(AppError::bad_request("a speed must be from 1 to 1000"))
        }
        _ => Ok(()),
    }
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
        action_k: row.try_get("action_k")?,
        slow_factor: row.try_get("slow_factor")?,
        delay_seconds: row.try_get("delay_seconds")?,
        default_speed: row.try_get("default_speed")?,
        phone_actors: row.try_get("phone_actors")?,
        run_rate: row.try_get("run_rate")?,
        pause_on_due: row.try_get("pause_on_due")?,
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

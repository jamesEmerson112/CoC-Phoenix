//! The game clock's endpoints: moving a campaign's clock, and what the two screens show of it.
//! Every route here needs the Keeper's key.
//!
//! APIs:
//! - `router`: every clock route under `/table`
//! - `keeper_clock`: the clock as the Keeper's screen receives it
//! - `phone_clock`: the clock as a phone receives it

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
}

/// Description: Gives the Keeper's screen the campaign's clock and its settings.
/// Inputs:
/// - `pool`: the database pool.
/// - `campaign_id`: the campaign.
/// Outputs: the clock as JSON.
pub async fn keeper_clock(pool: &PgPool, campaign_id: Uuid) -> AppResult<Value> {
    let mut conn = pool.acquire().await?;
    let row = load_clock(&mut conn, campaign_id, false).await?;
    let mut reply = when_json(row.world_seconds);
    reply["onPhones"] = json!(row.on_phones);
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

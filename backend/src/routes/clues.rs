//! The clue file on each phone, which is the log of everything the Keeper sent, and the state of
//! each clue of the story for the Keeper.
//!
//! APIs:
//! - `set_clue_state`: the Keeper's route that marks a clue hidden, hinted or found
//! - `log_handout`: adds one sent text or picture to the log
//! - `handouts_json`: everything one phone has been sent
//! - `handout_counts`: how many entries each phone's clue file holds
//! - `store_clues`: files a story's clues when the story is imported
//! - `clues_json`: the story's clues with their states

use crate::error::{AppError, AppResult};
use crate::extract::{AppJson, AppPath};
use crate::routes::table::{add_feed, require_keeper};
use crate::scenario::Graph;
use crate::table;
use crate::AppState;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgConnection, PgPool, Row};
use std::collections::HashMap;
use uuid::Uuid;

/// Description: The rule for which handouts `h` an investigator `i` may see. It is the only place
/// that decides this, for the phone's list and for the Keeper's counts.
/// Constraints: an item sent to one investigator is seen by that investigator alone. An item sent
/// to everyone is seen by those who had joined when it was sent.
const MAY_SEE: &str = "h.campaign_id = i.campaign_id AND (h.investigator_id = i.id \
     OR (h.investigator_id IS NULL AND h.sent_at >= i.joined_at))";

/// Description: The body of a request to change a clue's state.
/// Fields:
/// - `state`: `hidden`, `hinted` or `found`.
#[derive(Debug, Deserialize)]
pub struct SetClue {
    state: String,
}

/// Description: Marks a clue as hidden, hinted or found, and writes a feed line.
/// Inputs: the shared state, the Keeper's key, the campaign id, the clue's slug and its new state.
/// Outputs: the clue's slug, its name and its state.
/// Constraints: a clue that the campaign's current story does not name is not found. Setting the
/// state a clue already has changes nothing and writes no feed line.
pub async fn set_clue_state(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath((id, slug)): AppPath<(Uuid, String)>,
    AppJson(body): AppJson<SetClue>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    if !["hidden", "hinted", "found"].contains(&body.state.as_str()) {
        return Err(AppError::bad_request("state must be hidden, hinted or found"));
    }

    let mut tx = state.pool.begin().await?;
    let row = sqlx::query(
        "SELECT name, state FROM table_clues \
         WHERE campaign_id = $1 AND slug = $2 AND in_story FOR UPDATE",
    )
    .bind(id)
    .bind(&slug)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("clue {slug}")))?;
    let name: String = row.try_get("name")?;
    let before: String = row.try_get("state")?;

    if before != body.state {
        sqlx::query(
            "UPDATE table_clues SET state = $3, changed_at = now() WHERE campaign_id = $1 AND slug = $2",
        )
        .bind(id)
        .bind(&slug)
        .bind(&body.state)
        .execute(&mut *tx)
        .await?;
        let line = format!("The clue {name} was {before} and is now {}.", body.state);
        add_feed(&mut *tx, id, "clue", &line).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "slug": slug, "name": name, "state": body.state })))
}

/// Description: Adds a sent text or picture to the campaign's log, from which every phone's clue
/// file is read. A text sent without a title gets one from the node the table is in.
/// Inputs:
/// - `conn`: the open transaction that also changes what the phones show.
/// - `campaign_id`: the campaign.
/// - `investigator_id`: the one investigator it was sent to, or `None` for every phone.
/// - `item`: the item as the phones get it, or null for a clear.
/// Outputs: nothing on success. A clear is not logged.
pub async fn log_handout(
    conn: &mut PgConnection,
    campaign_id: Uuid,
    investigator_id: Option<Uuid>,
    item: &Value,
) -> AppResult<()> {
    if item.is_null() {
        return Ok(());
    }
    let field = |key: &str| item.get(key).and_then(Value::as_str).unwrap_or("");
    let picture_id = field("pictureId").parse::<Uuid>().ok();
    let node_title: Option<String> = sqlx::query(
        "SELECT (SELECT n->>'title' FROM jsonb_array_elements(story_graph->'nodes') AS n \
                 WHERE n->>'id' = current_node_id LIMIT 1) AS title \
         FROM table_campaigns WHERE id = $1",
    )
    .bind(campaign_id)
    .fetch_one(&mut *conn)
    .await?
    .try_get("title")?;

    sqlx::query(
        "INSERT INTO table_handouts \
           (id, campaign_id, investigator_id, kind, title, named, body, slot_kind, picture_id, picture_version) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, \
                 (SELECT filled_at FROM table_pictures WHERE id = $9))",
    )
    .bind(Uuid::new_v4())
    .bind(campaign_id)
    .bind(investigator_id)
    .bind(field("kind"))
    .bind(table::handout_title(field("title"), node_title.as_deref()))
    .bind(!field("title").trim().is_empty())
    .bind(field("text"))
    .bind(item.get("slotKind").and_then(Value::as_str))
    .bind(picture_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Description: Lists everything one investigator's phone has been sent.
/// Inputs:
/// - `pool`: the database pool.
/// - `investigator_id`: the investigator whose phone asks.
/// Outputs: the entries as JSON, newest first. A picture that its slot no longer holds has
/// `gone` set to true and no picture id.
/// Constraints: an entry sent to another investigator is never read, by the rule in `MAY_SEE`.
pub async fn handouts_json(pool: &PgPool, investigator_id: Uuid) -> AppResult<Vec<Value>> {
    let rows = sqlx::query(&format!(
        "SELECT h.id, h.kind, h.title, h.named, h.body, h.slot_kind, h.sent_at, \
                h.investigator_id IS NOT NULL AS private, \
                CASE WHEN p.bytes IS NOT NULL AND p.filled_at = h.picture_version THEN p.id END AS picture_id \
         FROM table_investigators i \
         JOIN table_handouts h ON {MAY_SEE} \
         LEFT JOIN table_pictures p ON p.id = h.picture_id \
         WHERE i.id = $1 ORDER BY h.seq DESC"
    ))
    .bind(investigator_id)
    .fetch_all(pool)
    .await?;

    let mut handouts = Vec::new();
    for row in rows {
        let kind: String = row.try_get("kind")?;
        let mut entry = json!({
            "id": row.try_get::<Uuid, _>("id")?,
            "kind": kind,
            "title": row.try_get::<String, _>("title")?,
            "named": row.try_get::<bool, _>("named")?,
            "private": row.try_get::<bool, _>("private")?,
            "at": row.try_get::<chrono::DateTime<chrono::Utc>, _>("sent_at")?,
        });
        if kind == "picture" {
            let picture_id: Option<Uuid> = row.try_get("picture_id")?;
            entry["slotKind"] = json!(row.try_get::<Option<String>, _>("slot_kind")?);
            entry["pictureId"] = json!(picture_id);
            entry["gone"] = json!(picture_id.is_none());
        } else {
            entry["text"] = json!(row.try_get::<String, _>("body")?);
        }
        handouts.push(entry);
    }
    Ok(handouts)
}

/// Description: Counts the entries in the clue file of each investigator of a campaign.
/// Inputs:
/// - `pool`: the database pool.
/// - `campaign_id`: the campaign.
/// Outputs: the number of entries by investigator id. An investigator with none is left out.
pub async fn handout_counts(pool: &PgPool, campaign_id: Uuid) -> AppResult<HashMap<Uuid, i64>> {
    let rows = sqlx::query(&format!(
        "SELECT i.id, count(*) AS held FROM table_investigators i \
         JOIN table_handouts h ON {MAY_SEE} WHERE i.campaign_id = $1 GROUP BY i.id"
    ))
    .bind(campaign_id)
    .fetch_all(pool)
    .await?;
    let mut counts = HashMap::new();
    for row in rows {
        counts.insert(row.try_get("id")?, row.try_get("held")?);
    }
    Ok(counts)
}

/// Description: Files an imported story's clues. A clue that is already there keeps its state and
/// the time it changed, and a new clue starts hidden.
/// Inputs:
/// - `conn`: the open transaction of the import.
/// - `campaign_id`: the campaign.
/// - `graph`: the compiled story.
/// Outputs: the number of clues the story names.
/// Constraints: a clue the story no longer names keeps its row and its state, and is not listed
/// until a story names it again.
pub async fn store_clues(conn: &mut PgConnection, campaign_id: Uuid, graph: &Graph) -> AppResult<usize> {
    sqlx::query("UPDATE table_clues SET in_story = FALSE WHERE campaign_id = $1")
        .bind(campaign_id)
        .execute(&mut *conn)
        .await?;
    let places = graph.clue_places();
    for (position, place) in places.iter().enumerate() {
        sqlx::query(
            "INSERT INTO table_clues (campaign_id, slug, name, remark, node_ids, stage_ids, position) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             ON CONFLICT (campaign_id, slug) DO UPDATE SET \
               name = EXCLUDED.name, remark = EXCLUDED.remark, node_ids = EXCLUDED.node_ids, \
               stage_ids = EXCLUDED.stage_ids, position = EXCLUDED.position, in_story = TRUE",
        )
        .bind(campaign_id)
        .bind(&place.slug)
        .bind(&place.name)
        .bind(&place.remark)
        .bind(serde_json::to_value(&place.node_ids)?)
        .bind(serde_json::to_value(&place.stage_ids)?)
        .bind(position as i32)
        .execute(&mut *conn)
        .await?;
    }
    Ok(places.len())
}

/// Description: Lists the clues of a campaign's current story, for the Keeper only.
/// Inputs:
/// - `pool`: the database pool.
/// - `campaign_id`: the campaign.
/// Outputs: the clues as JSON in story order, each with its remark, its places and its state.
pub async fn clues_json(pool: &PgPool, campaign_id: Uuid) -> AppResult<Vec<Value>> {
    let rows = sqlx::query(
        "SELECT slug, name, remark, node_ids, stage_ids, state, changed_at FROM table_clues \
         WHERE campaign_id = $1 AND in_story ORDER BY position",
    )
    .bind(campaign_id)
    .fetch_all(pool)
    .await?;
    let mut clues = Vec::new();
    for row in rows {
        clues.push(json!({
            "slug": row.try_get::<String, _>("slug")?,
            "name": row.try_get::<String, _>("name")?,
            "remark": row.try_get::<String, _>("remark")?,
            "nodeIds": row.try_get::<Value, _>("node_ids")?,
            "stageIds": row.try_get::<Value, _>("stage_ids")?,
            "state": row.try_get::<String, _>("state")?,
            "changedAt": row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("changed_at")?,
        }));
    }
    Ok(clues)
}

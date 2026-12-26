//! The play table's endpoints: a campaign, its story, its investigators, and its picture and
//! sound slots. Keeper routes need the Keeper's key. Player routes never carry Keeper notes.
//!
//! APIs:
//! - `router`: every route under `/table`
//! - `KEEPER_KEY_HEADER`: the request header that carries the Keeper's key
//! - `lan_address`: this computer's address on the local network

use crate::error::{AppError, AppResult};
use crate::extract::{AppJson, AppPath};
use crate::join_qr;
use crate::routes::clues;
use crate::scenario::{self, Graph, PropKind};
use crate::table::{self, Difficulty, Level, SlotState};
use crate::AppState;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use rand::Rng;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgPool, Row};
use std::collections::BTreeMap;
use uuid::Uuid;

/// Description: The request header that carries the Keeper's key.
pub const KEEPER_KEY_HEADER: &str = "x-keeper-key";

/// Description: The largest picture the table accepts, in bytes.
const MAX_PICTURE_BYTES: usize = 16 * 1024 * 1024;

/// Description: How many feed lines the Keeper's screen receives.
const FEED_LINES: i64 = 40;

/// Description: The body of a request to create a campaign.
/// Fields:
/// - `name`: the campaign's name.
#[derive(Debug, Deserialize)]
struct NewCampaign {
    name: String,
}

/// Description: The body of a request to move the table to a node.
/// Fields:
/// - `node_id`: the id of the node the table is now in.
/// - `via`: the action or the timed event that leads there, when it touches the game clock.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetNode {
    node_id: String,
    #[serde(default)]
    via: super::clock::Via,
}

/// Description: The body of a request to change what the players' phones show.
/// Fields:
/// - `kind`: `text`, `picture` or `clear`.
/// - `title`: a heading for shown text.
/// - `text`: the text to show.
/// - `picture_id`: the picture slot to show.
/// - `investigator_id`: the one investigator whose phone shows it, or nothing for every phone.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Show {
    kind: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    text: String,
    picture_id: Option<Uuid>,
    investigator_id: Option<Uuid>,
}

/// Description: The body of a request to change one of an investigator's four numbers.
/// Fields:
/// - `field`: `hp`, `sanity`, `luck` or `mp`.
/// - `delta`: the change, negative for a loss.
#[derive(Debug, Deserialize)]
struct Adjust {
    field: String,
    delta: i32,
}

/// Description: The query of a picture upload.
/// Fields:
/// - `name`: the slot's display name, used when the slot does not exist yet.
/// - `note`: a note for the slot.
#[derive(Debug, Deserialize, Default)]
struct PictureQuery {
    name: Option<String>,
    note: Option<String>,
}

/// Description: The body of a request to create or change a sound slot.
/// Fields:
/// - `name`: the slot's display name, used when the slot does not exist yet.
/// - `note`: a note for the slot.
/// - `url`: a web address to play, or an empty string to clear it.
#[derive(Debug, Deserialize, Default)]
struct SoundBody {
    name: Option<String>,
    note: Option<String>,
    url: Option<String>,
}

/// Description: The body of a request to keep a new note on the Keeper's screen.
/// Fields:
/// - `title`: the note's heading. An empty title becomes the word Note.
/// - `body`: the note's text.
/// - `url`: a web address the note points at, or nothing.
#[derive(Debug, Deserialize, Default)]
struct NewNote {
    #[serde(default)]
    title: String,
    #[serde(default)]
    body: String,
    url: Option<String>,
}

/// Description: The body of a request to join a campaign with an investigator.
/// Fields:
/// - `character_id`: a finalized character.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Join {
    character_id: Uuid,
}

/// Description: The body of a player's roll.
/// Fields:
/// - `subject`: the skill or characteristic name, or `Luck` or `Sanity`.
/// - `difficulty`: regular, hard or extreme.
/// - `rolled`: what the player's dice show, or `None` to let the server roll.
#[derive(Debug, Deserialize)]
struct PlayerRoll {
    subject: String,
    #[serde(default)]
    difficulty: Difficulty,
    rolled: Option<i32>,
}

/// Description: Builds every route of the play table.
/// Inputs: none.
/// Outputs: a router to nest under `/table`.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/campaigns", get(list_campaigns).post(create_campaign))
        .route("/campaigns/:id", get(keeper_snapshot))
        .route("/campaigns/:id/story", get(get_story).put(put_story))
        .route("/campaigns/:id/gaps", get(gaps))
        .route("/campaigns/:id/join-qr", get(get_join_qr))
        .route("/campaigns/:id/node", post(set_node))
        .route("/campaigns/:id/show", post(show))
        .route("/campaigns/:id/clues/:slug", put(clues::set_clue_state))
        .route(
            "/campaigns/:id/pictures/:kind/:slug/file",
            put(put_picture).delete(clear_picture),
        )
        .route("/campaigns/:id/sounds/:kind/:slug", put(put_sound))
        .route("/investigators/:id/adjust", post(adjust))
        .route("/pictures/:id/file", get(get_picture))
        .route("/notes", get(list_notes).post(create_note))
        .route("/notes/:id", axum::routing::delete(delete_note))
        .route("/notes/:id/picture", get(get_note_picture).put(put_note_picture))
        .route("/join/:code", get(join_info).post(join))
        .route("/play/:id", get(player_snapshot))
        .route("/play/:id/rolls", post(player_roll))
        .layer(DefaultBodyLimit::max(MAX_PICTURE_BYTES))
}

/// Description: Lists every campaign, for the Keeper's first screen.
/// Inputs: the shared state and the request headers, which must carry the Keeper's key.
/// Outputs: the campaigns, newest first, each with its id, name and join code.
async fn list_campaigns(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let rows = sqlx::query(
        "SELECT id, name, join_code, story_graph->>'title' AS story_title \
         FROM table_campaigns ORDER BY created_at DESC",
    )
    .fetch_all(&state.pool)
    .await?;

    let mut campaigns = Vec::new();
    for row in rows {
        campaigns.push(json!({
            "id": row.try_get::<Uuid, _>("id")?,
            "name": row.try_get::<String, _>("name")?,
            "joinCode": row.try_get::<String, _>("join_code")?,
            "storyTitle": row.try_get::<Option<String>, _>("story_title")?,
        }));
    }
    Ok(Json(json!({ "campaigns": campaigns })))
}

/// Description: Creates a campaign with a fresh join code.
/// Inputs: the shared state, the Keeper's key, and the campaign's name.
/// Outputs: the new campaign's id, name and join code.
async fn create_campaign(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppJson(body): AppJson<NewCampaign>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let name = body.name.trim();
    if name.is_empty() {
        return Err(AppError::bad_request("a campaign needs a name"));
    }

    let id = Uuid::new_v4();
    let join_code = table::make_join_code(&mut rand::thread_rng());
    sqlx::query("INSERT INTO table_campaigns (id, name, join_code) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(name)
        .bind(&join_code)
        .execute(&state.pool)
        .await?;

    Ok(Json(json!({ "id": id, "name": name, "joinCode": join_code })))
}

/// Description: Gives the Keeper's screen everything about one campaign.
/// Inputs: the shared state, the Keeper's key, and the campaign id.
/// Outputs: the campaign, its story graph, the current node's scene, clues, investigators,
/// picture slots, sound slots and feed, and the Keeper's notes, which are the same in every
/// campaign.
async fn keeper_snapshot(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let campaign = sqlx::query(
        "SELECT name, join_code, story_source, story_graph, current_node_id, shown, shown_seq \
         FROM table_campaigns WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("campaign {id}")))?;

    let investigator_rows = sqlx::query(
        "SELECT id, name, sheet, hp, sanity, luck, mp, last_change, shown, shown_seq, \
                COALESCE(last_seen_at > now() - interval '8 seconds', FALSE) AS online \
         FROM table_investigators WHERE campaign_id = $1 ORDER BY joined_at",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    let handout_counts = clues::handout_counts(&state.pool, id).await?;
    let mut investigators = Vec::new();
    for row in investigator_rows {
        let sheet: Value = row.try_get("sheet")?;
        let investigator_id: Uuid = row.try_get("id")?;
        investigators.push(json!({
            "id": investigator_id,
            "name": row.try_get::<String, _>("name")?,
            "career": sheet.pointer("/career/name"),
            "hp": row.try_get::<i32, _>("hp")?,
            "sanity": row.try_get::<i32, _>("sanity")?,
            "luck": row.try_get::<i32, _>("luck")?,
            "mp": row.try_get::<i32, _>("mp")?,
            "hpMax": stat_max(&sheet, "hp"),
            "mpMax": stat_max(&sheet, "mp"),
            "lastChange": row.try_get::<Option<Value>, _>("last_change")?,
            "online": row.try_get::<bool, _>("online")?,
            "privateShown": row.try_get::<Option<Value>, _>("shown")?,
            "privateShownSeq": row.try_get::<i64, _>("shown_seq")?,
            "handoutCount": handout_counts.get(&investigator_id).copied().unwrap_or(0),
        }));
    }

    let picture_rows = sqlx::query(
        "SELECT id, kind, slug, name, note, node_ids, bytes IS NOT NULL AS filled \
         FROM table_pictures WHERE campaign_id = $1 ORDER BY kind, name",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    let mut pictures = Vec::new();
    for row in picture_rows {
        pictures.push(json!({
            "id": row.try_get::<Uuid, _>("id")?,
            "kind": row.try_get::<String, _>("kind")?,
            "slug": row.try_get::<String, _>("slug")?,
            "name": row.try_get::<String, _>("name")?,
            "note": row.try_get::<String, _>("note")?,
            "nodeIds": row.try_get::<Value, _>("node_ids")?,
            "filled": row.try_get::<bool, _>("filled")?,
        }));
    }

    let sound_rows = sqlx::query(
        "SELECT id, kind, slug, name, note, node_ids, url \
         FROM table_sounds WHERE campaign_id = $1 ORDER BY kind, name",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    let mut sounds = Vec::new();
    for row in sound_rows {
        sounds.push(json!({
            "id": row.try_get::<Uuid, _>("id")?,
            "kind": row.try_get::<String, _>("kind")?,
            "slug": row.try_get::<String, _>("slug")?,
            "name": row.try_get::<String, _>("name")?,
            "note": row.try_get::<String, _>("note")?,
            "nodeIds": row.try_get::<Value, _>("node_ids")?,
            "url": row.try_get::<Option<String>, _>("url")?,
        }));
    }

    let feed_rows = sqlx::query(
        "SELECT id, kind, body, created_at FROM table_feed \
         WHERE campaign_id = $1 ORDER BY id DESC LIMIT $2",
    )
    .bind(id)
    .bind(FEED_LINES)
    .fetch_all(&state.pool)
    .await?;
    let mut feed = Vec::new();
    for row in feed_rows {
        feed.push(json!({
            "id": row.try_get::<i64, _>("id")?,
            "kind": row.try_get::<String, _>("kind")?,
            "body": row.try_get::<String, _>("body")?,
            "at": row.try_get::<chrono::DateTime<chrono::Utc>, _>("created_at")?,
        }));
    }

    let source: String = campaign.try_get("story_source")?;
    let current: Option<String> = campaign.try_get("current_node_id")?;
    let scene = scene_json(&source, current.as_deref())?;

    Ok(Json(json!({
        "campaign": {
            "id": id,
            "name": campaign.try_get::<String, _>("name")?,
            "joinCode": campaign.try_get::<String, _>("join_code")?,
            "currentNodeId": current,
            "shown": campaign.try_get::<Option<Value>, _>("shown")?,
            "shownSeq": campaign.try_get::<i64, _>("shown_seq")?,
        },
        "story": campaign.try_get::<Option<Value>, _>("story_graph")?,
        "scene": scene,
        "clues": clues::clues_json(&state.pool, id).await?,
        "investigators": investigators,
        "pictures": pictures,
        "sounds": sounds,
        "feed": feed,
        "notes": notes_json(&state.pool).await?,
        "clock": super::clock::keeper_clock(&state.pool, id).await?,
        "encounter": super::clock::keeper_encounter(&state.pool, id).await?,
        "phonesCanConnect": state.open_to_network,
        "lanAddress": if state.open_to_network { lan_address() } else { None },
    })))
}

/// Description: Gives the Keeper the story's source text, for editing.
/// Inputs: the shared state, the Keeper's key, and the campaign id.
/// Outputs: the story file as plain text.
async fn get_story(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
) -> AppResult<String> {
    require_keeper(&state, &headers)?;
    let row = sqlx::query("SELECT story_source FROM table_campaigns WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("campaign {id}")))?;
    Ok(row.try_get("story_source")?)
}

/// Description: Imports a story file into a campaign. It compiles the text, stores the source
/// and the graph, makes an empty picture or sound slot for everything the story names, and files
/// its clues.
/// Inputs: the shared state, the Keeper's key, the campaign id, and the story text as the body.
/// Outputs: the story's title, its counts and its warnings. A story with errors is refused
/// with status 400 and one detail line for each error.
/// Constraints: slots are added and updated, never removed, so a filled picture survives a
/// story that no longer names it.
async fn put_story(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
    source: String,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let graph = scenario::compile(&source);
    let lines: Vec<String> = graph
        .diagnostics
        .iter()
        .map(|d| format!("line {}: {}", d.line, d.message))
        .collect();
    if graph.has_errors() {
        return Err(AppError::with_details("the story file has errors", lines));
    }

    let mut tx = state.pool.begin().await?;
    let current: Option<String> =
        sqlx::query("SELECT current_node_id FROM table_campaigns WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("campaign {id}")))?
            .try_get("current_node_id")?;
    let keeps_place = current.as_deref().map(|c| graph.node(c).is_some()).unwrap_or(false);
    let node_id = if keeps_place { current } else { graph.start_node_id.clone() };

    sqlx::query(
        "UPDATE table_campaigns SET story_source = $2, story_graph = $3, current_node_id = $4 \
         WHERE id = $1",
    )
    .bind(id)
    .bind(&source)
    .bind(serde_json::to_value(&graph)?)
    .bind(&node_id)
    .execute(&mut *tx)
    .await?;

    let slots = collect_slots(&graph);
    let (mut pictures, mut sounds) = (0, 0);
    for slot in &slots {
        let node_ids = serde_json::to_value(&slot.node_ids)?;
        if slot.is_sound {
            sounds += 1;
            sqlx::query(
                "INSERT INTO table_sounds (id, campaign_id, kind, slug, name, note, node_ids, url) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
                 ON CONFLICT (campaign_id, kind, slug) DO UPDATE SET \
                   name = EXCLUDED.name, node_ids = EXCLUDED.node_ids, \
                   note = CASE WHEN EXCLUDED.note = '' THEN table_sounds.note ELSE EXCLUDED.note END, \
                   url = COALESCE(EXCLUDED.url, table_sounds.url)",
            )
            .bind(Uuid::new_v4())
            .bind(id)
            .bind(slot.kind)
            .bind(&slot.slug)
            .bind(&slot.name)
            .bind(&slot.note)
            .bind(node_ids)
            .bind(&slot.url)
            .execute(&mut *tx)
            .await?;
        } else {
            pictures += 1;
            sqlx::query(
                "INSERT INTO table_pictures (id, campaign_id, kind, slug, name, note, node_ids) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7) \
                 ON CONFLICT (campaign_id, kind, slug) DO UPDATE SET \
                   name = EXCLUDED.name, node_ids = EXCLUDED.node_ids, \
                   note = CASE WHEN EXCLUDED.note = '' THEN table_pictures.note ELSE EXCLUDED.note END",
            )
            .bind(Uuid::new_v4())
            .bind(id)
            .bind(slot.kind)
            .bind(&slot.slug)
            .bind(&slot.name)
            .bind(&slot.note)
            .bind(node_ids)
            .execute(&mut *tx)
            .await?;
        }
    }

    let clue_count = clues::store_clues(&mut tx, id, &graph).await?;
    let body = format!(
        "Story imported: {} ({} nodes, {} picture slots, {} sound slots).",
        graph.title,
        graph.nodes.len(),
        pictures,
        sounds
    );
    add_feed(&mut *tx, id, "story", &body).await?;
    tx.commit().await?;

    Ok(Json(json!({
        "title": graph.title,
        "nodes": graph.nodes.len(),
        "pictureSlots": pictures,
        "soundSlots": sounds,
        "clues": clue_count,
        "warnings": lines,
        "currentNodeId": node_id,
    })))
}

/// Description: Moves the table to a node of the story.
/// Inputs: the shared state, the Keeper's key, the campaign id, and the node id.
/// Outputs: the node id that is now current.
async fn set_node(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
    AppJson(body): AppJson<SetNode>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let row = sqlx::query(
        "SELECT (SELECT n->>'title' FROM jsonb_array_elements(story_graph->'nodes') AS n \
                 WHERE n->>'id' = $2) AS title \
         FROM table_campaigns WHERE id = $1",
    )
    .bind(id)
    .bind(&body.node_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("campaign {id}")))?;
    let title: Option<String> = row.try_get("title")?;
    let Some(title) = title else {
        return Err(AppError::bad_request("the story has no node with that id"));
    };

    super::clock::before_move(&state.pool, id, &body.node_id, &body.via).await?;
    sqlx::query("UPDATE table_campaigns SET current_node_id = $2 WHERE id = $1")
        .bind(id)
        .bind(&body.node_id)
        .execute(&state.pool)
        .await?;
    add_feed(&state.pool, id, "node", &format!("The table moved to: {title}.")).await?;
    Ok(Json(json!({ "currentNodeId": body.node_id })))
}

/// Description: Changes what every player's phone shows: a text, a picture, or nothing. With an
/// investigator id it changes only what that investigator's phone shows. A text or a picture is
/// also added to the clue files.
/// Inputs: the shared state, the Keeper's key, the campaign id, and what to show.
/// Outputs: what is now shown, or the reply of `show_to_one` for one phone.
/// Constraints: only a filled picture slot of the same campaign can be shown.
async fn show(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
    AppJson(body): AppJson<Show>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let (shown, line) = match body.kind.as_str() {
        "clear" => (Value::Null, "The players' screens were cleared.".to_string()),
        "text" => {
            if body.text.trim().is_empty() {
                return Err(AppError::bad_request("there is no text to show"));
            }
            (
                json!({ "kind": "text", "title": body.title, "text": body.text }),
                "Read-aloud text was sent to the players.".to_string(),
            )
        }
        "picture" => {
            let picture_id = body
                .picture_id
                .ok_or_else(|| AppError::bad_request("a picture needs its pictureId"))?;
            let row = sqlx::query(
                "SELECT name, kind FROM table_pictures \
                 WHERE id = $1 AND campaign_id = $2 AND bytes IS NOT NULL",
            )
            .bind(picture_id)
            .bind(id)
            .fetch_optional(&state.pool)
            .await?
            .ok_or_else(|| AppError::bad_request("that slot has no picture yet"))?;
            let name: String = row.try_get("name")?;
            let kind: String = row.try_get("kind")?;
            (
                json!({ "kind": "picture", "pictureId": picture_id, "title": name, "slotKind": kind }),
                format!("A picture was shown to the players: {name}."),
            )
        }
        _ => return Err(AppError::bad_request("kind must be text, picture or clear")),
    };
    if let Some(investigator_id) = body.investigator_id {
        return show_to_one(&state.pool, id, investigator_id, &shown).await;
    }

    let mut tx = state.pool.begin().await?;
    let updated = sqlx::query(
        "UPDATE table_campaigns SET shown = $2, shown_seq = shown_seq + 1 WHERE id = $1",
    )
    .bind(id)
    .bind(&shown)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("campaign {id}")));
    }
    clues::log_handout(&mut tx, id, None, &shown).await?;
    add_feed(&mut *tx, id, "show", &line).await?;
    tx.commit().await?;
    Ok(Json(json!({ "shown": shown })))
}

/// Description: Changes what one investigator's phone shows and nobody else's, and writes the feed
/// line that names the investigator.
/// Inputs:
/// - `pool`: the database pool.
/// - `campaign_id`: the campaign.
/// - `investigator_id`: the investigator whose phone it is.
/// - `item`: the item as every phone would get it, or null to clear the phone's private item.
/// Outputs: the investigator's id, the private item their phone now holds, and its sequence
/// number.
/// Constraints: an investigator of another campaign is not found, and then nothing is written.
async fn show_to_one(
    pool: &PgPool,
    campaign_id: Uuid,
    investigator_id: Uuid,
    item: &Value,
) -> AppResult<Json<Value>> {
    let sent = item;
    let item = table::private_item(item);
    let mut tx = pool.begin().await?;
    let row = sqlx::query(
        "UPDATE table_investigators SET shown = $3, shown_seq = shown_seq + 1 \
         WHERE id = $1 AND campaign_id = $2 RETURNING name, shown_seq",
    )
    .bind(investigator_id)
    .bind(campaign_id)
    .bind(&item)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("investigator {investigator_id}")))?;
    let name: String = row.try_get("name")?;
    let seq: i64 = row.try_get("shown_seq")?;
    clues::log_handout(&mut tx, campaign_id, Some(investigator_id), sent).await?;
    add_feed(&mut *tx, campaign_id, "show", &table::private_show_line(&name, item.as_ref())).await?;
    tx.commit().await?;

    Ok(Json(json!({
        "investigatorId": investigator_id,
        "privateShown": item,
        "privateShownSeq": seq,
    })))
}

/// Description: Puts a picture into a slot, and makes the slot first when it does not exist.
/// This is how a pasted picture is filed under a character, a location or an item.
/// Inputs: the shared state, the Keeper's key, the campaign id, the slot's kind and slug, an
/// optional name and note in the query, the `Content-Type` header, and the picture as the body.
/// Outputs: the slot's id, kind, slug and name.
/// Constraints: the content type must be an image type, and the body must not be empty.
async fn put_picture(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath((id, kind, slug)): AppPath<(Uuid, String, String)>,
    Query(query): Query<PictureQuery>,
    body: Bytes,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    if !["character", "location", "item"].contains(&kind.as_str()) {
        return Err(AppError::bad_request("kind must be character, location or item"));
    }
    let slug = scenario::slug(&slug);
    if slug.is_empty() {
        return Err(AppError::bad_request("the slot needs a name with letters or digits"));
    }
    let mime = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    if !mime.starts_with("image/") {
        return Err(AppError::bad_request("send the picture with an image Content-Type"));
    }
    if body.is_empty() {
        return Err(AppError::bad_request("the picture is empty"));
    }

    let name = query.name.unwrap_or_else(|| slug.replace('-', " "));
    let row = sqlx::query(
        "INSERT INTO table_pictures (id, campaign_id, kind, slug, name, note, mime, bytes, filled_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, now()) \
         ON CONFLICT (campaign_id, kind, slug) DO UPDATE SET \
           mime = EXCLUDED.mime, bytes = EXCLUDED.bytes, filled_at = now(), \
           note = CASE WHEN EXCLUDED.note = '' THEN table_pictures.note ELSE EXCLUDED.note END \
         RETURNING id, name",
    )
    .bind(Uuid::new_v4())
    .bind(id)
    .bind(&kind)
    .bind(&slug)
    .bind(&name)
    .bind(query.note.unwrap_or_default())
    .bind(&mime)
    .bind(body.as_ref())
    .fetch_one(&state.pool)
    .await
    .map_err(not_found_on_missing_campaign(id))?;

    let stored_name: String = row.try_get("name")?;
    add_feed(&state.pool, id, "picture", &format!("A picture was filed under {kind}: {stored_name}.")).await?;
    Ok(Json(json!({
        "id": row.try_get::<Uuid, _>("id")?,
        "kind": kind,
        "slug": slug,
        "name": stored_name,
    })))
}

/// Description: Empties a picture slot and keeps the slot.
/// Inputs: the shared state, the Keeper's key, the campaign id, and the slot's kind and slug.
/// Outputs: status 204.
async fn clear_picture(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath((id, kind, slug)): AppPath<(Uuid, String, String)>,
) -> AppResult<StatusCode> {
    require_keeper(&state, &headers)?;
    sqlx::query(
        "UPDATE table_pictures SET mime = NULL, bytes = NULL, filled_at = NULL \
         WHERE campaign_id = $1 AND kind = $2 AND slug = $3",
    )
    .bind(id)
    .bind(&kind)
    .bind(&slug)
    .execute(&state.pool)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Description: Creates a music, ambience or sound slot, or changes its link, name or note.
/// Inputs: the shared state, the Keeper's key, the campaign id, the slot's kind and slug, and
/// the fields to set.
/// Outputs: the slot's id, kind, slug, name and link.
/// Constraints: a link must start with `http://` or `https://`. An empty link clears it.
async fn put_sound(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath((id, kind, slug)): AppPath<(Uuid, String, String)>,
    AppJson(body): AppJson<SoundBody>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    if !["music", "ambience", "sound"].contains(&kind.as_str()) {
        return Err(AppError::bad_request("kind must be music, ambience or sound"));
    }
    let slug = scenario::slug(&slug);
    if slug.is_empty() {
        return Err(AppError::bad_request("the slot needs a name with letters or digits"));
    }
    let url = body.url.map(|u| u.trim().to_string());
    if let Some(u) = &url {
        if !u.is_empty() && !u.starts_with("http://") && !u.starts_with("https://") {
            return Err(AppError::bad_request("a link must start with http:// or https://"));
        }
    }
    let sets_url = url.is_some();
    let url = url.filter(|u| !u.is_empty());

    let row = sqlx::query(
        "INSERT INTO table_sounds (id, campaign_id, kind, slug, name, note, url) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (campaign_id, kind, slug) DO UPDATE SET \
           name = COALESCE($8, table_sounds.name), \
           note = COALESCE($9, table_sounds.note), \
           url = CASE WHEN $10 THEN EXCLUDED.url ELSE table_sounds.url END \
         RETURNING id, name, url",
    )
    .bind(Uuid::new_v4())
    .bind(id)
    .bind(&kind)
    .bind(&slug)
    .bind(body.name.clone().unwrap_or_else(|| slug.replace('-', " ")))
    .bind(body.note.clone().unwrap_or_default())
    .bind(&url)
    .bind(&body.name)
    .bind(&body.note)
    .bind(sets_url)
    .fetch_one(&state.pool)
    .await
    .map_err(not_found_on_missing_campaign(id))?;

    Ok(Json(json!({
        "id": row.try_get::<Uuid, _>("id")?,
        "kind": kind,
        "slug": slug,
        "name": row.try_get::<String, _>("name")?,
        "url": row.try_get::<Option<String>, _>("url")?,
    })))
}

/// Description: Changes one of an investigator's four numbers, as the Keeper's ruling.
/// Inputs: the shared state, the Keeper's key, the investigator id, the field and the change.
/// Outputs: the field, its new value, and the change that was applied after clamping.
async fn adjust(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
    AppJson(body): AppJson<Adjust>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let column = match body.field.as_str() {
        "hp" | "sanity" | "luck" | "mp" => body.field.as_str(),
        _ => return Err(AppError::bad_request("field must be hp, sanity, luck or mp")),
    };

    let mut tx = state.pool.begin().await?;
    let row = sqlx::query(&format!(
        "SELECT campaign_id, name, sheet, {column} AS current FROM table_investigators \
         WHERE id = $1 FOR UPDATE"
    ))
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("investigator {id}")))?;
    let campaign_id: Uuid = row.try_get("campaign_id")?;
    let name: String = row.try_get("name")?;
    let sheet: Value = row.try_get("sheet")?;
    let current: i32 = row.try_get("current")?;

    let value = table::clamp_stat(current, body.delta, stat_max(&sheet, column));
    let applied = value - current;
    sqlx::query(&format!(
        "UPDATE table_investigators SET {column} = $2, last_change = $3 WHERE id = $1"
    ))
    .bind(id)
    .bind(value)
    .bind(json!({ "field": column, "delta": applied, "at": chrono::Utc::now() }))
    .execute(&mut *tx)
    .await?;

    let label = match column {
        "hp" => "hit points",
        "sanity" => "Sanity",
        "luck" => "Luck",
        _ => "magic points",
    };
    let verb = if applied < 0 { "lost" } else { "gained" };
    let line = format!("{name} {verb} {} {label}, now {value}.", applied.abs());
    add_feed(&mut *tx, campaign_id, "state", &line).await?;
    tx.commit().await?;

    Ok(Json(json!({ "field": column, "value": value, "delta": applied })))
}

/// Description: Serves a picture's bytes. Players load a picture through this route after the
/// Keeper shows it, so it needs no key and is guarded only by the slot's random id.
/// Inputs: the shared state and the picture slot's id.
/// Outputs: the picture with its content type, or status 404 when the slot is empty.
async fn get_picture(State(state): State<AppState>, AppPath(id): AppPath<Uuid>) -> AppResult<Response> {
    let row = sqlx::query("SELECT mime, bytes FROM table_pictures WHERE id = $1 AND bytes IS NOT NULL")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("picture {id}")))?;
    let mime: String = row.try_get("mime")?;
    let bytes: Vec<u8> = row.try_get("bytes")?;
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "no-cache".to_string()),
        ],
        bytes,
    )
        .into_response())
}

/// Description: Tells a player what a join code leads to, before they pick an investigator.
/// Inputs: the shared state and the code as typed.
/// Outputs: the campaign's name, the investigators already at the table, and the finalized
/// characters that are not at this table yet.
async fn join_info(State(state): State<AppState>, AppPath(code): AppPath<String>) -> AppResult<Json<Value>> {
    let (campaign_id, name) = campaign_by_code(&state.pool, &code).await?;

    let seated = sqlx::query(
        "SELECT id, name, sheet->'career'->>'name' AS career FROM table_investigators \
         WHERE campaign_id = $1 ORDER BY joined_at",
    )
    .bind(campaign_id)
    .fetch_all(&state.pool)
    .await?;
    let available = sqlx::query(
        "SELECT c.id, c.sheet->>'name' AS name, c.sheet->'career'->>'name' AS career \
         FROM characters c \
         WHERE c.status = 'finalized' AND NOT EXISTS ( \
           SELECT 1 FROM table_investigators t WHERE t.campaign_id = $1 AND t.character_id = c.id) \
         ORDER BY c.finalized_at DESC LIMIT 50",
    )
    .bind(campaign_id)
    .fetch_all(&state.pool)
    .await?;

    let card = |row: &sqlx::postgres::PgRow, key: &str| -> AppResult<Value> {
        Ok(json!({
            key: row.try_get::<Uuid, _>("id")?,
            "name": row.try_get::<Option<String>, _>("name")?,
            "career": row.try_get::<Option<String>, _>("career")?,
        }))
    };
    let seated: Vec<Value> = seated
        .iter()
        .map(|r| card(r, "investigatorId"))
        .collect::<AppResult<_>>()?;
    let available: Vec<Value> = available
        .iter()
        .map(|r| card(r, "characterId"))
        .collect::<AppResult<_>>()?;

    Ok(Json(json!({ "campaignName": name, "seated": seated, "available": available })))
}

/// Description: Lists what a campaign still needs before it can be run. It is the checklist
/// for filling in a story: pictures without a file, sounds without a link, and thin nodes.
/// Inputs: the shared state, the request headers and the campaign id.
/// Outputs: the report as plain text.
async fn gaps(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
) -> AppResult<Response> {
    require_keeper(&state, &headers)?;
    let source: Option<String> = sqlx::query("SELECT story_source FROM table_campaigns WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("campaign {id}")))?
        .try_get("story_source")?;
    let graph = source.filter(|text| !text.trim().is_empty()).map(|text| scenario::compile(&text));

    let slot_rows = sqlx::query(
        "SELECT kind, slug, name, bytes IS NOT NULL AS filled, FALSE AS is_sound \
           FROM table_pictures WHERE campaign_id = $1 \
         UNION ALL \
         SELECT kind, slug, name, COALESCE(url, '') <> '' AS filled, TRUE AS is_sound \
           FROM table_sounds WHERE campaign_id = $1 \
         ORDER BY kind, name",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    let (mut pictures, mut sounds) = (Vec::new(), Vec::new());
    for row in slot_rows {
        let slot = SlotState {
            kind: row.try_get("kind")?,
            slug: row.try_get("slug")?,
            name: row.try_get("name")?,
            filled: row.try_get("filled")?,
        };
        if row.try_get::<bool, _>("is_sound")? {
            sounds.push(slot);
        } else {
            pictures.push(slot);
        }
    }

    let report = table::gaps_report(graph.as_ref(), &pictures, &sounds);
    Ok(([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], report).into_response())
}

/// Description: Draws the QR code that a phone's camera reads to join a campaign. The code
/// holds the address the Keeper's menu bar shows, with the join code added.
/// Inputs: the shared state, the Keeper's key and `Host` header, and the campaign id.
/// Outputs: the code as an SVG picture.
async fn get_join_qr(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
) -> AppResult<Response> {
    require_keeper(&state, &headers)?;
    let code: String = sqlx::query("SELECT join_code FROM table_campaigns WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("campaign {id}")))?
        .try_get("join_code")?;

    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("localhost");
    let lan = if state.open_to_network { lan_address() } else { None };
    let address = join_qr::join_address(lan.as_deref(), host, &code);
    let picture = join_qr::join_qr_svg(&address)
        .map_err(|_| AppError::bad_request("the join address is too long for a QR code"))?;

    Ok((
        [
            (header::CONTENT_TYPE, "image/svg+xml"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        picture,
    )
        .into_response())
}

/// Description: Seats a finalized character at a campaign's table. The frozen sheet is copied,
/// and the four numbers that move during play start at the sheet's values. A character picture
/// slot is made for the investigator's portrait.
/// Inputs: the shared state, the join code, and the character id.
/// Outputs: the investigator id the phone uses from then on.
/// Constraints: a draft character is refused. Joining twice returns the same investigator.
async fn join(
    State(state): State<AppState>,
    AppPath(code): AppPath<String>,
    AppJson(body): AppJson<Join>,
) -> AppResult<Json<Value>> {
    let (campaign_id, _) = campaign_by_code(&state.pool, &code).await?;
    let row = sqlx::query("SELECT sheet FROM characters WHERE id = $1 AND status = 'finalized'")
        .bind(body.character_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::bad_request("that investigator is not finished yet"))?;
    let sheet: Value = row.try_get("sheet")?;
    let name = sheet
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Unnamed")
        .to_string();
    let start = |path: &str| sheet.pointer(path).and_then(Value::as_i64).unwrap_or(0) as i32;

    let inserted = sqlx::query(
        "INSERT INTO table_investigators (id, campaign_id, character_id, name, sheet, hp, sanity, luck, mp) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) \
         ON CONFLICT (campaign_id, character_id) DO NOTHING RETURNING id",
    )
    .bind(Uuid::new_v4())
    .bind(campaign_id)
    .bind(body.character_id)
    .bind(&name)
    .bind(&sheet)
    .bind(start("/derived/hitPoints"))
    .bind(start("/derived/sanity"))
    .bind(start("/derived/luck"))
    .bind(start("/derived/magicPoints"))
    .fetch_optional(&state.pool)
    .await?;

    let investigator_id: Uuid = match inserted {
        Some(row) => {
            sqlx::query(
                "INSERT INTO table_pictures (id, campaign_id, kind, slug, name, note, node_ids) \
                 VALUES ($1, $2, 'character', $3, $4, 'Investigator portrait', '[]'::jsonb) \
                 ON CONFLICT (campaign_id, kind, slug) DO NOTHING",
            )
            .bind(Uuid::new_v4())
            .bind(campaign_id)
            .bind(scenario::slug(&name))
            .bind(&name)
            .execute(&state.pool)
            .await?;
            add_feed(&state.pool, campaign_id, "join", &format!("{name} joined the table.")).await?;
            row.try_get("id")?
        }
        None => sqlx::query(
            "SELECT id FROM table_investigators WHERE campaign_id = $1 AND character_id = $2",
        )
        .bind(campaign_id)
        .bind(body.character_id)
        .fetch_one(&state.pool)
        .await?
        .try_get("id")?,
    };
    Ok(Json(json!({ "investigatorId": investigator_id })))
}

/// Description: Gives a player's phone everything it may show, and marks the player as
/// connected. It carries the player's own sheet, numbers and portrait, the party's names,
/// whatever the Keeper is showing, and the phone's clue file. It never carries the story, Keeper notes or other players' sheets.
/// Inputs: the shared state and the investigator id.
/// Outputs: the campaign's name, the investigator, the party, what every phone shows, what this
/// phone alone shows, and everything this phone has been sent.
/// Constraints: the private item is read from the investigator's own row only.
async fn player_snapshot(State(state): State<AppState>, AppPath(id): AppPath<Uuid>) -> AppResult<Json<Value>> {
    let row = sqlx::query(
        "UPDATE table_investigators i SET last_seen_at = now() FROM table_campaigns c \
         WHERE i.id = $1 AND c.id = i.campaign_id \
         RETURNING i.campaign_id, i.name, i.sheet, i.hp, i.sanity, i.luck, i.mp, i.last_change, \
                   i.shown AS private_shown, i.shown_seq AS private_shown_seq, \
                   c.name AS campaign_name, c.shown, c.shown_seq",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("investigator {id}")))?;
    let campaign_id: Uuid = row.try_get("campaign_id")?;

    let party_rows = sqlx::query(
        "SELECT name, sheet->'career'->>'name' AS career, \
                COALESCE(last_seen_at > now() - interval '8 seconds', FALSE) AS online \
         FROM table_investigators WHERE campaign_id = $1 AND id <> $2 ORDER BY joined_at",
    )
    .bind(campaign_id)
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    let name: String = row.try_get("name")?;
    let portrait = sqlx::query(
        "SELECT id, EXTRACT(EPOCH FROM filled_at)::BIGINT AS version FROM table_pictures \
         WHERE campaign_id = $1 AND kind = 'character' AND slug = $2 AND bytes IS NOT NULL",
    )
    .bind(campaign_id)
    .bind(scenario::slug(&name))
    .fetch_optional(&state.pool)
    .await?
    .map(|found| -> AppResult<Value> {
        Ok(json!({
            "pictureId": found.try_get::<Uuid, _>("id")?,
            "version": found.try_get::<Option<i64>, _>("version")?,
        }))
    })
    .transpose()?;

    let mut party = Vec::new();
    for member in party_rows {
        party.push(json!({
            "name": member.try_get::<String, _>("name")?,
            "career": member.try_get::<Option<String>, _>("career")?,
            "online": member.try_get::<bool, _>("online")?,
        }));
    }

    Ok(Json(json!({
        "campaignName": row.try_get::<String, _>("campaign_name")?,
        "me": {
            "id": id,
            "name": name,
            "portrait": portrait,
            "sheet": row.try_get::<Value, _>("sheet")?,
            "hp": row.try_get::<i32, _>("hp")?,
            "sanity": row.try_get::<i32, _>("sanity")?,
            "luck": row.try_get::<i32, _>("luck")?,
            "mp": row.try_get::<i32, _>("mp")?,
            "lastChange": row.try_get::<Option<Value>, _>("last_change")?,
        },
        "party": party,
        "shown": row.try_get::<Option<Value>, _>("shown")?,
        "shownSeq": row.try_get::<i64, _>("shown_seq")?,
        "privateShown": row.try_get::<Option<Value>, _>("private_shown")?,
        "privateShownSeq": row.try_get::<i64, _>("private_shown_seq")?,
        "clock": super::clock::phone_clock(&state.pool, campaign_id).await?,
        "encounter": super::clock::phone_encounter(&state.pool, campaign_id, id).await?,
        "handouts": clues::handouts_json(&state.pool, id).await?,
    })))
}

/// Description: Records a player's roll. The value comes from the frozen sheet, or from the
/// current Luck or Sanity, and never from the phone.
/// Inputs: the shared state, the investigator id, and the roll.
/// Outputs: the subject, the value, the number rolled, whether the server rolled it, and the
/// grade.
/// Constraints: a typed roll must be from 1 to 100.
async fn player_roll(
    State(state): State<AppState>,
    AppPath(id): AppPath<Uuid>,
    AppJson(body): AppJson<PlayerRoll>,
) -> AppResult<Json<Value>> {
    let row = sqlx::query("SELECT campaign_id, name, sheet, luck, sanity FROM table_investigators WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("investigator {id}")))?;
    let campaign_id: Uuid = row.try_get("campaign_id")?;
    let name: String = row.try_get("name")?;
    let sheet: Value = row.try_get("sheet")?;

    let subject = body.subject.trim();
    let (label, value) = if subject.eq_ignore_ascii_case("luck") {
        ("Luck".to_string(), row.try_get::<i32, _>("luck")?)
    } else if subject.eq_ignore_ascii_case("sanity") {
        ("Sanity".to_string(), row.try_get::<i32, _>("sanity")?)
    } else {
        sheet_value(&sheet, subject)
            .ok_or_else(|| AppError::bad_request("the sheet has no skill or characteristic with that name"))?
    };

    let (rolled, server_rolled) = match body.rolled {
        Some(typed) if (1..=100).contains(&typed) => (typed, false),
        Some(_) => return Err(AppError::bad_request("a roll is a number from 1 to 100")),
        None => (rand::thread_rng().gen_range(1..=100), true),
    };
    let grade = table::grade(rolled, value, body.difficulty);

    let level = match grade.level {
        Level::Critical => "a critical success",
        Level::Extreme => "an extreme success",
        Level::Hard => "a hard success",
        Level::Regular => "a regular success",
        Level::Failure => "a failure",
        Level::Fumble => "a fumble",
    };
    let difficulty = match body.difficulty {
        Difficulty::Regular => "regular",
        Difficulty::Hard => "hard",
        Difficulty::Extreme => "extreme",
    };
    let verdict = if grade.passed { "Passed" } else { "Failed" };
    let dice = if server_rolled { "server dice" } else { "own dice" };
    let line = format!(
        "{name} rolled {label} ({difficulty}): {rolled} against {}, {level}. {verdict}. ({dice})",
        grade.target
    );
    add_feed(&state.pool, campaign_id, "roll", &line).await?;

    Ok(Json(json!({
        "subject": label,
        "value": value,
        "difficulty": body.difficulty,
        "rolled": rolled,
        "serverRolled": server_rolled,
        "grade": grade,
    })))
}

/// Description: Lists the Keeper's notes.
/// Inputs: the shared state and the Keeper's key.
/// Outputs: the notes, newest first, each with its id, title, text, link and whether it holds
/// a picture.
async fn list_notes(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    Ok(Json(json!({ "notes": notes_json(&state.pool).await? })))
}

/// Description: Keeps a new note: a title with a link, some text, or both. A picture is added
/// to it afterwards.
/// Inputs: the shared state, the Keeper's key, and the note's title, text and link.
/// Outputs: the note's id and title.
/// Constraints: a link must start with `http://` or `https://`.
async fn create_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppJson(body): AppJson<NewNote>,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let url = body.url.map(|u| u.trim().to_string()).filter(|u| !u.is_empty());
    if let Some(u) = &url {
        if !u.starts_with("http://") && !u.starts_with("https://") {
            return Err(AppError::bad_request("a link must start with http:// or https://"));
        }
    }
    let title = match body.title.trim() {
        "" => "Note".to_string(),
        typed => typed.to_string(),
    };
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO table_notes (id, title, body, url) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(&title)
        .bind(body.body.trim())
        .bind(&url)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "id": id, "title": title })))
}

/// Description: Removes a note and its picture.
/// Inputs: the shared state, the Keeper's key, and the note's id.
/// Outputs: status 204, whether or not the note existed.
async fn delete_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
) -> AppResult<StatusCode> {
    require_keeper(&state, &headers)?;
    sqlx::query("DELETE FROM table_notes WHERE id = $1")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Description: Puts a picture into a note, in place of any picture it held.
/// Inputs: the shared state, the Keeper's key, the note's id, the `Content-Type` header, and
/// the picture as the body.
/// Outputs: the note's id.
/// Constraints: the content type must be an image type, and the body must not be empty.
async fn put_note_picture(
    State(state): State<AppState>,
    headers: HeaderMap,
    AppPath(id): AppPath<Uuid>,
    body: Bytes,
) -> AppResult<Json<Value>> {
    require_keeper(&state, &headers)?;
    let mime = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    if !mime.starts_with("image/") {
        return Err(AppError::bad_request("send the picture with an image Content-Type"));
    }
    if body.is_empty() {
        return Err(AppError::bad_request("the picture is empty"));
    }
    sqlx::query("UPDATE table_notes SET mime = $2, bytes = $3 WHERE id = $1 RETURNING id")
        .bind(id)
        .bind(&mime)
        .bind(body.as_ref())
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("note {id}")))?;
    Ok(Json(json!({ "id": id })))
}

/// Description: Serves a note's picture. An image element cannot send the Keeper's key, so
/// this route needs none and is guarded only by the note's random id.
/// Inputs: the shared state and the note's id.
/// Outputs: the picture with its content type, or status 404 when the note holds none.
async fn get_note_picture(State(state): State<AppState>, AppPath(id): AppPath<Uuid>) -> AppResult<Response> {
    let row = sqlx::query("SELECT mime, bytes FROM table_notes WHERE id = $1 AND bytes IS NOT NULL")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("note {id}")))?;
    let mime: String = row.try_get("mime")?;
    let bytes: Vec<u8> = row.try_get("bytes")?;
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "no-cache".to_string()),
        ],
        bytes,
    )
        .into_response())
}

/// Description: One picture or sound slot gathered from a story's props.
/// Fields:
/// - `kind`: the slot kind as the database stores it.
/// - `is_sound`: true for music, ambience and sound, false for the three picture kinds.
/// - `slug`, `name`: the slot's id within its kind, and its display name.
/// - `note`: the first remark the story gives it.
/// - `url`: the first web address the story gives it.
/// - `node_ids`: the nodes that name it.
struct Slot {
    kind: &'static str,
    is_sound: bool,
    slug: String,
    name: String,
    note: String,
    url: Option<String>,
    node_ids: Vec<String>,
}

/// Description: Gathers a story's props into one slot per kind and slug.
/// Inputs:
/// - `graph`: a compiled story.
/// Outputs: the slots, each with every node that names it.
fn collect_slots(graph: &Graph) -> Vec<Slot> {
    let mut slots: BTreeMap<(PropKind, String), Slot> = BTreeMap::new();
    for (node_id, prop) in graph.all_props() {
        let kind = match prop.kind {
            PropKind::Character => "character",
            PropKind::Location => "location",
            PropKind::Item => "item",
            PropKind::Music => "music",
            PropKind::Ambience => "ambience",
            PropKind::Sound => "sound",
        };
        let slot = slots.entry((prop.kind, prop.slug.clone())).or_insert_with(|| Slot {
            kind,
            is_sound: matches!(prop.kind, PropKind::Music | PropKind::Ambience | PropKind::Sound),
            slug: prop.slug.clone(),
            name: prop.name.clone(),
            note: String::new(),
            url: None,
            node_ids: Vec::new(),
        });
        if slot.note.is_empty() {
            slot.note = prop.remark.clone();
        }
        if slot.url.is_none() {
            slot.url = prop.url.clone();
        }
        if let Some(node_id) = node_id {
            if !slot.node_ids.iter().any(|n| n == node_id) {
                slot.node_ids.push(node_id.to_string());
            }
        }
    }
    slots.into_values().collect()
}

/// Description: Chooses what sets the scene for the node the table is on.
/// Inputs:
/// - `source`: the story file's text.
/// - `node_id`: the current node, or `None`.
/// Outputs: the music, the ambience and the location, each null when the story names none, or
/// null when the table is on no node.
/// Constraints: the text is compiled again each time, so a campaign imported before scenes
/// existed has its scenes without another import.
fn scene_json(source: &str, node_id: Option<&str>) -> AppResult<Value> {
    let Some(node_id) = node_id else {
        return Ok(Value::Null);
    };
    let graph = scenario::compile(source);
    Ok(serde_json::to_value(graph.scene(node_id))?)
}

/// Description: Reads every note without its picture's bytes.
/// Inputs:
/// - `pool`: the database pool.
/// Outputs: the notes as JSON, newest first.
async fn notes_json(pool: &PgPool) -> AppResult<Vec<Value>> {
    let rows = sqlx::query(
        "SELECT id, title, body, url, bytes IS NOT NULL AS has_picture, created_at \
         FROM table_notes ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await?;
    let mut notes = Vec::new();
    for row in rows {
        notes.push(json!({
            "id": row.try_get::<Uuid, _>("id")?,
            "title": row.try_get::<String, _>("title")?,
            "body": row.try_get::<String, _>("body")?,
            "url": row.try_get::<Option<String>, _>("url")?,
            "hasPicture": row.try_get::<bool, _>("has_picture")?,
            "at": row.try_get::<chrono::DateTime<chrono::Utc>, _>("created_at")?,
        }));
    }
    Ok(notes)
}

/// Description: Refuses a request that does not carry the Keeper's key.
/// Inputs:
/// - `state`: the shared state, which holds the key.
/// - `headers`: the request headers.
/// Outputs: nothing on success, or a 401 error.
pub(crate) fn require_keeper(state: &AppState, headers: &HeaderMap) -> AppResult<()> {
    let sent = headers
        .get(KEEPER_KEY_HEADER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if sent == state.keeper_key.as_ref() {
        Ok(())
    } else {
        Err(AppError::rejection(
            StatusCode::UNAUTHORIZED,
            "this needs the Keeper's key",
        ))
    }
}

/// Description: Finds a campaign by a join code as a player typed it.
/// Inputs:
/// - `pool`: the database pool.
/// - `code`: the code as typed.
/// Outputs: the campaign's id and name, or a not-found error.
async fn campaign_by_code(pool: &PgPool, code: &str) -> AppResult<(Uuid, String)> {
    let row = sqlx::query("SELECT id, name FROM table_campaigns WHERE join_code = $1")
        .bind(table::tidy_join_code(code))
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("a campaign with that code".to_string()))?;
    Ok((row.try_get("id")?, row.try_get("name")?))
}

/// Description: Adds one line to a campaign's feed.
/// Inputs:
/// - `exec`: the pool or an open transaction.
/// - `campaign_id`: the campaign.
/// - `kind`: a short word for the kind of line.
/// - `body`: the line as the Keeper reads it.
/// Outputs: nothing on success.
pub(crate) async fn add_feed<'e, E>(exec: E, campaign_id: Uuid, kind: &str, body: &str) -> AppResult<()>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query("INSERT INTO table_feed (campaign_id, kind, body) VALUES ($1, $2, $3)")
        .bind(campaign_id)
        .bind(kind)
        .bind(body)
        .execute(exec)
        .await?;
    Ok(())
}

/// Description: Looks up a skill or characteristic on a frozen sheet by name or id.
/// Inputs:
/// - `sheet`: the frozen sheet.
/// - `subject`: the name as the phone or the story wrote it, in any case.
/// Outputs: the name as the sheet spells it and its value, or `None`.
pub(super) fn sheet_value(sheet: &Value, subject: &str) -> Option<(String, i32)> {
    for list in ["skills", "characteristics"] {
        for entry in sheet.get(list).and_then(Value::as_array).into_iter().flatten() {
            let name = entry.get("name").and_then(Value::as_str).unwrap_or("");
            let id = entry.get("id").and_then(Value::as_str).unwrap_or("");
            if name.eq_ignore_ascii_case(subject) || id.eq_ignore_ascii_case(subject) {
                let value = entry.get("value").and_then(Value::as_i64).unwrap_or(0) as i32;
                return Some((name.to_string(), value));
            }
        }
    }
    None
}

/// Description: Gives the highest value one of the four moving numbers may take.
/// Inputs:
/// - `sheet`: the frozen sheet.
/// - `field`: `hp`, `mp`, `sanity` or `luck`.
/// Outputs: the sheet's hit points or magic points, or 99 for Sanity and Luck.
fn stat_max(sheet: &Value, field: &str) -> i32 {
    let derived = |path: &str| sheet.pointer(path).and_then(Value::as_i64).unwrap_or(0) as i32;
    match field {
        "hp" => derived("/derived/hitPoints"),
        "mp" => derived("/derived/magicPoints"),
        _ => 99,
    }
}

/// Description: Turns a foreign-key failure on the campaign into a not-found error.
/// Inputs:
/// - `id`: the campaign id the request named.
/// Outputs: a function that maps a database error to the API's error type.
pub(super) fn not_found_on_missing_campaign(id: Uuid) -> impl Fn(sqlx::Error) -> AppError {
    move |error| match &error {
        sqlx::Error::Database(db) if db.is_foreign_key_violation() => {
            AppError::NotFound(format!("campaign {id}"))
        }
        _ => AppError::Database(error),
    }
}

/// Description: Finds this computer's address on the local network, for the join address the
/// Keeper reads out.
/// Inputs: none.
/// Outputs: the address, or `None` when the computer has no route to a network.
/// Constraints: it opens a UDP socket and sends nothing.
pub fn lan_address() -> Option<String> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

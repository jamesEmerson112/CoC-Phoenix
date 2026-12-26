//! Serves the two screens of the play table: the Keeper's desktop view and the player's phone
//! view, with their shared stylesheet, their scripts and the example story.
//!
//! APIs:
//! - `router`: the routes `/`, `/keeper`, `/play` and `/web/:file`

use crate::error::{AppError, AppResult};
use crate::extract::AppPath;
use crate::AppState;
use axum::http::header;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::Router;
use std::path::Path;

/// Description: One file of the web front end.
/// Fields:
/// - `name`: the file name.
/// - `folder`: the folder under `backend/` that holds it.
/// - `mime`: the content type it is served with.
/// - `embedded`: the file's text as it was when the server was built.
struct WebFile {
    name: &'static str,
    folder: &'static str,
    mime: &'static str,
    embedded: &'static str,
}

/// Description: Every file the front end is made of. Nothing else is served.
const WEB_FILES: [WebFile; 9] = [
    WebFile {
        name: "keeper.html",
        folder: "web",
        mime: "text/html; charset=utf-8",
        embedded: include_str!("../../web/keeper.html"),
    },
    WebFile {
        name: "play.html",
        folder: "web",
        mime: "text/html; charset=utf-8",
        embedded: include_str!("../../web/play.html"),
    },
    WebFile {
        name: "style-a.css",
        folder: "web",
        mime: "text/css; charset=utf-8",
        embedded: include_str!("../../web/style-a.css"),
    },
    WebFile {
        name: "keeper.js",
        folder: "web",
        mime: "text/javascript; charset=utf-8",
        embedded: include_str!("../../web/keeper.js"),
    },
    WebFile {
        name: "play.js",
        folder: "web",
        mime: "text/javascript; charset=utf-8",
        embedded: include_str!("../../web/play.js"),
    },
    WebFile {
        name: "keeper-clock.js",
        folder: "web",
        mime: "text/javascript; charset=utf-8",
        embedded: include_str!("../../web/keeper-clock.js"),
    },
    WebFile {
        name: "keeper-timeline.js",
        folder: "web",
        mime: "text/javascript; charset=utf-8",
        embedded: include_str!("../../web/keeper-timeline.js"),
    },
    WebFile {
        name: "play-clock.js",
        folder: "web",
        mime: "text/javascript; charset=utf-8",
        embedded: include_str!("../../web/play-clock.js"),
    },
    WebFile {
        name: "example_story.md",
        folder: "content",
        mime: "text/markdown; charset=utf-8",
        embedded: include_str!("../../content/example_story.md"),
    },
];

/// Description: Builds the routes that serve the two screens.
/// Inputs: none.
/// Outputs: a router to merge at the root.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(|| async { Redirect::temporary("/play") }))
        .route("/keeper", get(|| async { serve("keeper.html") }))
        .route("/play", get(|| async { serve("play.html") }))
        .route("/web/:file", get(web_file))
}

/// Description: Serves one named file of the front end.
/// Inputs: the file name from the path.
/// Outputs: the file, or a not-found error for a name that is not in the list.
async fn web_file(AppPath(file): AppPath<String>) -> AppResult<Response> {
    serve(&file)
}

/// Description: Builds the response for one front-end file. The copy on disk is used when it
/// can be read, so an edit shows on the next reload. The copy built into the server is used
/// otherwise, so the server also runs from any folder.
/// Inputs:
/// - `name`: the file name.
/// Outputs: the file with its content type, or a not-found error.
fn serve(name: &str) -> AppResult<Response> {
    let file = WEB_FILES
        .iter()
        .find(|f| f.name == name)
        .ok_or_else(|| AppError::NotFound(format!("file {name}")))?;
    let on_disk = Path::new(env!("CARGO_MANIFEST_DIR")).join(file.folder).join(file.name);
    let text = std::fs::read_to_string(on_disk).unwrap_or_else(|_| file.embedded.to_string());
    Ok((
        [
            (header::CONTENT_TYPE, file.mime),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        text,
    )
        .into_response())
}

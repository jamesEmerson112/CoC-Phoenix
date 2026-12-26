//! CoC Phoenix - character signup backend.
//!
//! Architecture (from `docs/design/01-signup-wizard-spec.md`):
//!
//! * **Answers as inputs.** Postgres stores the player's answers ([`model::Answers`]) and
//!   nothing else while a character is a draft.
//! * **The sheet is a projection.** [`projection::project`] recomputes it on every read from
//!   the answers plus the content pack. Pure, deterministic, database-free.
//! * **Finalize freezes.** The projected sheet is snapshotted into the row and answers stop
//!   accepting mutations.
//!
//! The rules modules ([`allocator`], [`derived`], [`dice`]) never touch I/O, so they are unit
//! tested without a database.

pub mod allocator;
pub mod clock;
pub mod config;
pub mod content;
pub mod db;
pub mod derived;
pub mod dice;
pub mod error;
pub mod extract;
pub mod join_qr;
pub mod model;
pub mod projection;
pub mod routes;
pub mod scenario;
pub mod seed;
pub mod table;

use content::Catalog;
use sqlx::PgPool;
use std::sync::Arc;

/// Shared handler state: the connection pool, the immutable content catalogue, the key that
/// guards the Keeper's routes of the play table, and whether the server listens beyond this
/// computer, which decides whether the Keeper's screen shows an address for phones.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub catalog: Arc<Catalog>,
    pub keeper_key: Arc<str>,
    pub open_to_network: bool,
}

impl AppState {
    pub fn new(pool: PgPool, catalog: Catalog) -> AppState {
        // The key comes from KEEPER_KEY. Without one, a random key is made for this run.
        let keeper_key = std::env::var("KEEPER_KEY")
            .ok()
            .filter(|key| !key.trim().is_empty())
            .unwrap_or_else(table::random_key);
        AppState {
            pool,
            catalog: Arc::new(catalog),
            keeper_key: keeper_key.into(),
            open_to_network: false,
        }
    }
}

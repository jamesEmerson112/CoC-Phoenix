# Code Map — Where Each Feature Lands in the Existing Backend (draft)

**Status:** draft for review, 2026-12-24. Nothing here is built. This is a reading of the code as
it stands and a suggestion about shape. It contains no code, and the layout is yours to change.

The feature specs say what to build. This document says where it would go in `backend/`, what in
the existing code it can reuse, and what in the existing code has to change.

---

## 1. The shape that is there now

`backend/src` is about 6,000 lines in four kinds of file.

| Kind | Files | Rule it follows |
|---|---|---|
| Pure rules | `allocator.rs`, `derived.rs`, `dice.rs`, `projection.rs`, `model.rs`, `content.rs` | No I/O. Unit tests sit in the same file and need no database. |
| Database | `db.rs` | Every SQL statement in the project. Functions take an executor, so they run inside or outside a transaction. |
| HTTP | `routes/mod.rs`, `routes/characters.rs`, `routes/content.rs`, `extract.rs`, `error.rs` | Handlers are thin. `AppJson` and `AppPath` make extractor failures use the error envelope. `AppError` is the one error type. |
| Wiring | `lib.rs`, `main.rs`, `config.rs`, `seed.rs`, `bin/gen_seed.rs` | `AppState` holds the pool and the content catalogue. `main` connects, migrates, upserts the content pack, loads the catalogue and serves. |

Tests are in three places. Unit tests are inside the modules. `tests/spec_suite/` is pure and
derived from the signup spec. `tests/db_lifecycle.rs` calls `db` functions against a live
Postgres.

One pattern in `db.rs` is the model for most of what follows. `mutate_answers` opens a
transaction, locks the character row, lets a closure edit the answers, writes them back and
commits. Every play-state change in `06-live-sheet-and-play-state.md` §3 is that same shape with
a different row.

---

## 2. The pattern to keep

Each feature splits the same three ways.

1. **The rules go in a pure module.** Damage thresholds, roll grading, the Sanity loss function,
   the mark test and the chase arithmetic are all functions from numbers to numbers. Each spec's
   test list starts with the cases for these, and none of them needs a database.
2. **The SQL goes in the database layer.** `db.rs` is 345 lines now and would grow several times
   over. Turning it into a `db/` directory with one file per feature keeps each one readable.
3. **The handler joins them.** It reads the request, calls the pure function, runs one
   transaction, and then publishes to the room. Publishing comes after the commit, never before
   (`05-campaign-room.md` §8.5).

The order of work in every spec follows from this: pure module and its tests first, then the
table, then the route.

---

## 3. Feature by feature

| Feature | Pure module | Database | Routes | Elsewhere |
|---|---|---|---|---|
| Accounts (`04`) | Tokens, token hashing, the username and password rules. | Users and sessions. The owner condition on every character query. | `routes/auth.rs`. The handlers in `routes/characters.rs` gain a current-user parameter. | Two extractors in `extract.rs`. An `Unauthorized` variant on `AppError`. Two settings in `Config`. A same-origin check in `routes/mod.rs` where `CorsLayer::permissive()` is now. A password-reset program beside `bin/gen_seed.rs`. |
| Campaign room (`05`) | The join code: its alphabet, making one, tidying what a player typed. The visibility filter that turns a full snapshot into what one caller may see. | Campaigns, memberships, attached investigators. | `routes/campaigns.rs`, and the stream route. | The hub. It is not pure and it is not SQL: it is in-memory state, and it joins the pool and the catalogue in `AppState`. |
| Live sheet (`06`) | The damage function. Healing and the other clamps. The test for whether an event can be voided. | The state row, the event log, conditions. One helper that locks the state row, appends an event and updates the row, modelled on `mutate_answers`. | `routes/investigators.rs`. | |
| Rolls (`07`) | Grading a roll. Working out the Luck and push options. Server dice with a shared units die, which belongs in `dice.rs`. | Rolls and roll requests. | `routes/rolls.rs`. | The `rules` settings, read into a struct with defaults. |
| Sanity (`08`) | The loss-expression parser. The loss function. | Checks, targets, traits. | `routes/sanity.rs`. | |
| Improvement (`09`) | The mark test. The improvement test. The crossing of 90. | Growth, marks, phases, steps. | `routes/improvement.rs`. | Nothing in the content pack changes. See §5. |
| Chases (`10`) | Everything in §4 of that spec. It is the largest pure module of the seven. | The four chase tables. | `routes/chases.rs`. | |
| Shareable sheet (`11`) | Nothing new. It reuses the token functions from accounts. | Share links. | `routes/share.rs`. | |
| Scenario format (`03`) | The parser and the diagram emitter. | None until a scenario is stored in a campaign. | None until then. | The loss-expression parser from the Sanity feature is reused for `- Sanity 1/1D4` lines. |

**What a "current user" changes.** Every handler written after accounts takes the current user
as a parameter. Every database function that loads something private takes the user's id and
puts it in the `WHERE` clause. That one habit is the whole of the access control in these specs.

---

## 4. What the existing code already gives

These exist today and the specs can lean on them.

| Need | Already there |
|---|---|
| Half and fifth of a value, for roll targets and live skill values | `derived::half`, `derived::fifth` |
| A d100, a d10, and any number of dice of any size | `dice::roll_d100`, `dice::roll_d10`, `dice::roll_dice` |
| A random source that can cross an `await` | `routes/characters.rs` uses `StdRng::from_entropy()` and says why in a comment |
| Checking a number a player typed against what the dice allow | The `validate_declared_*` functions in `dice.rs` are the pattern |
| Hit points, magic points, Sanity and Luck at the start of play | `sheet.derived` on the frozen sheet |
| MOV and DEX for a chase | `sheet.derived.moveRate` and `sheet.characteristics` |
| Every skill's value, half and fifth | `sheet.skills`, which lists every skill in the pack, with or without points |
| JSON errors in one envelope | `AppError`, `AppJson`, `AppPath` |
| Tests that drive a router with no socket and no database | The tests at the bottom of `extract.rs`, using `tower` |

Two things are not where one might look for them.

- **Credit Rating is not in `sheet.skills`.** `projection.rs` gives it its own block,
  `sheet.creditRating`. Rolling it or awarding to it means looking there.
- **A skill's base is not always a number.** `content::SkillBase` has a fixed form, a form for
  half of DEX, and a form for EDU.

---

## 5. What in the existing code has to change

Most of the work is new files. These are the edits to files that exist.

**For accounts**

- `routes/mod.rs`: remove `CorsLayer::permissive()`, add the same-origin check as a layer in
  front of the router, add the auth routes.
- `config.rs`: two new values, the allowed origins and the switch for the cookie's `Secure`
  attribute (`04-accounts-and-ownership.md` §4).
- `error.rs`: `AppError` gains an `Unauthorized` variant that maps to 401, for a request with no
  session (`04-accounts-and-ownership.md` §5).
- `routes/characters.rs`: the five handlers take the current user. `create_character` makes a
  guest when there is none.
- `db.rs`: `create_character` takes an owner. `get_character`, `get_character_for_update`,
  `update_answers`, `finalize_character`, `mutate_answers` and `finalize_atomically` take one too
  and filter on it.
- `tests/db_lifecycle.rs`: it calls those functions directly, so every call gains an owner. The
  test needs a user row to exist first.
- `tests/spec_suite/` is untouched. It is pure.
- The router tests in `extract.rs` are untouched. They build a bare router of their own around
  a stand-in handler, which does not have the same-origin layer. A new test that goes through
  the real router has to send an `Origin` header on anything that is not a GET, or it is
  refused.

**For the campaign room**

- `lib.rs`: `AppState` gains the hub.
- `error.rs`: `AppError` gains a `Forbidden` variant that maps to 403, for a member whose role
  does not allow a route (`05-campaign-room.md` §6).
- `main.rs`: nothing, if `AppState::new` builds the hub itself.

**For improvement, nothing.** An earlier draft of `09-skill-improvement.md` added a Cthulhu Mythos
skill to the starter pack. `tests/spec_suite/roster_and_lifecycle.rs` has a test that fails if the
creation catalogue holds one, and `01-signup-wizard-spec.md` §5 says why. The spec now keeps
Cthulhu Mythos out of the pack (§3.4 there). So `starter_pack.json`, `content.rs`, `seed.rs` and
the golden-sheet tests stay as they are, and the mark test reads the `credit_rating` flag that
`content::Skill` already has.

**The prototype.** `prototype/README.md` says the six pure modules and the content pack are picked
up when the prototype is rebuilt, and that route logic is mirrored by hand in its
`wasm/src/lib.rs`. Accounts change who may call the character routes and not what those routes
validate, so the mirror should not need an edit. It is worth one look when that work lands.

**Nothing in the specs changes** `allocator.rs`, `projection.rs` or `model.rs`. Creation stays as
it is, and play is built beside it.

---

## 6. Crates

I read `Cargo.toml`, `Cargo.lock` and the crate sources in the local Cargo cache, and for
`axum-extra` and the `cookie` crate the public source on GitHub. I compiled nothing, so treat
this as a list to check and not as a tested build.

| Need | Crate | State today |
|---|---|---|
| Password hashing | `argon2` | Not a dependency. Version 0.5 fits the declared `rust-version` of 1.75. Version 0.6 needs 1.85. |
| Hashing a session or share token | `sha2` | In `Cargo.lock` at 0.10.9 through other crates. Would become a direct dependency. |
| Writing a token as text | `base64` | In `Cargo.lock` at 0.21.7 through other crates. Would become a direct dependency. |
| Random bytes for a token | `rand` | Already a direct dependency. |
| Server-Sent Events | `axum` 0.7.9 | `axum::response::sse` has `Sse`, `Event` and `KeepAlive`. |
| The room's broadcast channel | `tokio` | Needs the `sync` feature, which `Cargo.toml` does not list. |
| A broadcast receiver as a stream | `tokio-stream` | In `Cargo.lock` at 0.1.19 through other crates. `wrappers::BroadcastStream` is behind its `sync` feature. |
| Reading and setting a cookie | `axum-extra` | Not a dependency. `axum` 0.7 has no cookie helper of its own. Version 0.9.6 of `axum-extra`, read from its public source, declares `rust-version` 1.66 and builds on `axum` 0.7.8 or later. Its `cookie` feature gives a `CookieJar` that works as an extractor and as part of a response. It brings in the `cookie` crate at 0.18. That crate's manifest for 0.18.1 declares no minimum Rust version and uses the 2018 edition, so only a build will show whether it fits 1.75. One cookie can also be read from the `Cookie` header by hand. |

No feature in specs `06` to `11` needs a crate beyond these.

---

## 7. A first week, if it helps

The roadmap gives the order of features. Inside the first one, this is the order that keeps the
build green at every step.

1. The pure auth module and its unit tests. Nothing else changes yet.
2. The accounts migration, and the user and session queries in the database layer.
3. The two extractors, and `Unauthorized` on `AppError`.
4. `POST /characters` creating a guest. The other four character handlers taking the current
   user. `tests/db_lifecycle.rs` updated in the same change, since it stops compiling otherwise.
5. Register, sign in, sign out, and `GET /auth/me`.
6. The same-origin check, and `CorsLayer::permissive()` removed.

Steps 1 to 3 change no existing behaviour. Step 4 is the one that does, and it is the one to
review most carefully: after it, an investigator created without a cookie belongs to a guest, and
nobody else can read it.

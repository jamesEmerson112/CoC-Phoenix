# CoC Phoenix

A Call of Cthulhu 7th Edition tracker — backend-first, free hosted web app. Currently in the
**design phase**: no application code exists yet, only research and design docs.

## What this is

- A tracker for running CoC 7e games: character creation now, then campaigns, dice, combat,
  sanity, chases.
- **Era: modern day** (following the Japanese CoC community's default). Era is a content-pack
  tag; classic 1920s is a future pack, not a v1 dimension.
- **Priority #1:** the player signup wizard — a new player builds a complete investigator in
  under 2 minutes. Spec: `docs/design/01-signup-wizard-spec.md`.
- Tech stack: **Rust + PostgreSQL** (axum + sqlx + tokio). Backend code lives in `backend/`.

## Repo map

- `docs/context/` — 16 research docs on CoC 7e rules, prior art, and licensing, written for
  backend design. `00-INDEX.md` is the annotated index; `90-backend-implications.md` is the
  synthesis (candidate entities, derived-value formulas, state machines, 163 open questions) and
  the starting point for any backend design work. Rules docs are `10`–`19`, environment `20`–`21`,
  runtime layer the two `30`s.
- `docs/design/` — numbered design specs. `01-signup-wizard-spec.md` is the signup flow +
  starter content roster (17 careers, 17 hobbies, allocation rules) and is the handoff brief for
  the UI prototype.
- `prototype/` — throwaway, browser-only build of the signup wizard (2026-11-10, user-requested):
  the backend's pure rules modules compiled to WebAssembly plus a phone-sized UI. Not the real
  front end. `prototype/README.md` covers building it and what must be kept in sync by hand.
- `backend/web/`, `backend/src/scenario.rs`, `backend/src/table.rs`, `backend/src/routes/table.rs`
  — the **play table slice** (2026-12-24, user-requested): the Keeper's desktop screen at
  `/keeper`, the player's phone view at `/play`, the story file compiler, picture slots, music
  and sound slots, story stages described through the five senses, and the Keeper's notes, for
  a table on one local network. `docs/design/15-play-table-slice.md`
  covers running it, filling a campaign in, and how it differs from specs `04` to `07`.
- `backend/src/clock.rs`, `backend/src/join_qr.rs`, `backend/src/routes/clock.rs`,
  `backend/src/routes/clues.rs`, and `keeper-clock.js`, `keeper-timeline.js` and
  `play-clock.js` in `backend/web/` — the **table features of 2026-12-25** (user-requested):
  sending to one phone only, the clue file and clue states, SET THE SCENE with an ambience
  channel, the game clock with the action timeline, and joining by QR code. Specs `16` to
  `20` in `docs/design/` cover them, one each, and `15` §10 is the index.
- `backend/private/` — ignored by git. Story files and pictures that must not be committed.

## Decisions already made (don't re-litigate)

- Character-first signup (no campaign/Keeper required to create a character); characters are
  account-scoped, attached to campaigns later.
- Free hosted deployment under Chaosium's Fan Material Policy; bundled starter content ships as a
  fan-policy ContentPack. All other rules-content tables ship empty.
- Sheets are **projections over persisted answers** (answers-as-inputs); allocation is fully
  deterministic (same answers → same sheet); drafts are live, finalize freezes seed values.
- Dice: server rolls by default, manual "rolled at home" entry supported
  (`diceSource: server | declared`); unlimited rerolls at creation.
- Jack of All Trades career carries a +10 Luck perk — an explicit, toggleable house rule.
- Art direction is **Style A** (1-bit pixel, two colours, DotGothic16, window panels) from the
  owner's "Investigator Sheet Style Studies" design artifact, for the investigator sheet and the
  Keeper's screens (decided 2026-12-24; `docs/design/02-feature-roadmap.md` §5.2). The wizard
  boards in those studies are A × B, which adds one red. Look at the owner's artifacts before
  drawing or describing any interface.

## Working rules

- **The user writes the code themselves** (decided 2026-08-14). Claude's role on this project is
  design discussion, rules lookup, code review, debugging help, and docs — do NOT implement
  features or spawn coding agents unless the user explicitly asks.
- The signup backend in `backend/` was finished via an ultracode workflow on 2026-08-14
  (explicitly user-requested): build clean, **177 tests green** including a 64-test
  spec-derived suite (`backend/tests/spec_suite/`) and 4 live-DB lifecycle tests smoke-tested
  against Dockerized Postgres. Known gaps, deliberate for this pass:
  - **Fan-policy notice is not yet displayed anywhere** (required by
    `docs/context/21-licensing-and-ip.md` before hosting — needs an /about route, API root,
    and README inclusion).
  - **No auth**: `characters.owner_id` is always NULL — any client can read/patch/finalize any
    character by UUID. Do not expose publicly as-is.
  - CORS is `permissive()` — local development only.
- The play table slice was written by Claude on 2026-12-24, because the owner asked to see the
  Keeper's view, the phone view, the picture, music and sound placeholders and the story format
  running that day. Like the signup backend and the prototype, it is an explicit exception to
  the rule above.
  **209 tests green** with it. Its gaps, deliberate for this pass: no accounts (a phone is
  trusted by the investigator id it holds, and the Keeper by one shared key), polling every two
  seconds in place of a live stream, and no undo. It is for a home network only.
- Five table features were written by Claude's coding agents on 2026-12-25, because the owner
  picked them from a list of suggestions and said to fan out and build them. This is another
  explicit exception to the rule above. **254 tests green** with them. Migrations `0006` to
  `0009` belong to them and are frozen like the earlier ones. The action timeline is the
  owner's house rule and not the round structure of the published rules: there are no
  rounds, and each actor acts once every K / speed seconds. Each of specs `16` to `20` lists
  the choices the owner has not confirmed, and questions 156 to 163 in
  `docs/context/90-backend-implications.md` gather them.
- **When the owner asks for a campaign to be filled in** (said on 2026-12-24: "I will ask you to
  fill in the gaps for me"): the owner pastes a story, and Claude writes it in the format of
  `docs/design/03-scenario-format.md`, imports it with `bash backend/tools/table.sh`, and reads back
  what is still missing. A story taken from a published scenario goes in `backend/private/` and
  the database only, never in a tracked file.

- **IP safety is a hard constraint.** Never copy Chaosium text, tables, art, or stat blocks into
  this repo — docs and content are always written in our own words with our own numbers. Test
  fixtures use invented entities only. The required fan-policy notice text lives in
  `docs/context/21-licensing-and-ip.md`.
- The exact rules mechanics (formulas, thresholds, pipelines) are already captured in
  `docs/context/` — check there before re-deriving or guessing a rule. Unresolved rules
  questions live in `90-backend-implications.md` §E; add new ones there rather than deciding
  silently.
- Docs convention: one file per topic, numbered prefix ordering (`NN-topic.md`), design specs in
  `docs/design/`, research/context in `docs/context/`.
- Use forward slashes in paths.

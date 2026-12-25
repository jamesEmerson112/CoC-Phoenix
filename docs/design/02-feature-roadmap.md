# Feature Roadmap — after signup (draft)

**Status:** draft for review, 2026-12-24. Nothing here is built. The signup backend and the
throwaway prototype are the only code in the repo.

This document orders the features agreed in conversation on 2026-12-24 and names the decisions
each one waits on. It builds on `01-signup-wizard-spec.md` §12, which already said the full
tracker should extend the signup slice and not replace it. The detailed rules mechanics stay in
`docs/context/`. This document points at them and does not restate them.

A note on words: the research docs say **Keeper** where the conversation said DM. They mean the
same role. This document uses Keeper so that it matches the other docs.

---

## 1. Scope

**In, in this order of dependency**

| # | Feature | One-line meaning |
|---|---|---|
| 1 | Accounts and ownership | A player signs in and only they (and their Keeper) can change their investigator. |
| 2 | Campaign as a room | The Keeper opens a campaign, shares a code, and players join it with a character. |
| 3 | Live sheet on the phone | The phone replaces the paper sheet during play: current HP, Sanity, Luck, skills. |
| 4 | Percentile roll recording | The player rolls real dice, types the d100 result, and the app works out the success level. |
| 5 | Sanity tracker | Sanity checks, losses, thresholds, and a history per investigator. |
| 6 | Skill improvement | Skills get marked during play and improved between scenarios. |
| 7 | Chase tracker | A chain of locations with hazards and barriers that the Keeper drives. |
| A | Shareable sheet | A read-only link and a print view. Runs alongside 2 to 7. |
| B | Scenario format | A Markdown-style story format that compiles to a branch diagram. See `03-scenario-format.md`. Runs alongside everything. |

**The detailed spec for each feature**

| # | Spec |
|---|---|
| 1 | `04-accounts-and-ownership.md` |
| 2 | `05-campaign-room.md` |
| 3 | `06-live-sheet-and-play-state.md` |
| 4 | `07-roll-recording.md` |
| 5 | `08-sanity-tracker.md` |
| 6 | `09-skill-improvement.md` |
| 7 | `10-chase-tracker.md` |
| A | `11-shareable-sheet.md` |
| B | `03-scenario-format.md` |
| all | `12-screens.md`, which says what the player's phone and the Keeper's screen show for every feature |
| all | `13-names-and-routes.md`, one list of every route, live message, event kind, condition and setting |
| all | `14-code-map.md`, which says where each feature lands in the existing backend code |

Section 4 below is the short version of each. Where a spec and this roadmap differ, the spec is
the later and more careful document.

**Later, agreed but not planned yet:** maps. The chase tracker stores locations as an ordered
list so that a map can give them positions later without a rewrite.

**Dropped for now:** extra content packs (a 1920s pack, Keeper-authored careers). The starter pack
stays as it is.

**Undecided:** the combat tracker. It was on the list of ten and got no answer. It is left out of
the order below until there is one. It would sit after feature 4 and share its turn-order
machinery with the chase tracker (`30-session-scene-and-game-time.md` §3).

**Parked:** the fan-policy notice. See §6.

---

## 2. Assumptions to confirm

These are my readings of the conversation. Each one changes the plan if it is wrong.

1. **Physical dice are the default.** The app does not simulate dice in general. A roll is entered
   through the existing `declared` dice source. A "roll for me" button that asks the server for a
   single d100 is optional and cheap, because `dice.rs` already has `roll_d100`.
2. **Two roles only.** Keeper and Player. The Co-Keeper and Spectator roles in
   `30-authority-visibility-and-event-log.md` §1.1 are not built. The role column still holds a
   role name, so they can be added later.
3. **One Keeper, one group, for now.** "The DM, which is me" reads as a single table of friends.
   The schema below still scopes roles per campaign, because that costs one extra column and
   avoids a rewrite if a second group appears.
4. **"Artifact" in the dictated message meant the owner's design artifact.** I first read it as
   "the app should have artwork". The owner meant the "Investigator Sheet Style Studies"
   artifact and chose Style A from it on 2026-12-24. §5.2 records the choice.

The specs rest on more than these four. The larger defaults they chose are recorded as open
questions in `90-backend-implications.md` §E: questions 128 to 136 from this roadmap, and 137 to
151 from the feature specs. The specs also lean on older questions in that section, such as 1,
8, 12, 13, 16, 65, 66, 75 and 83, and each spec names the ones it uses. Smaller choices have no
question of their own. They are stated in the spec at the place where they are made.

**Hosting at first, stated by the owner on 2026-12-24.** The Keeper uses a computer, and the
players' phones reach it over the same local network. The first host is likely a Mac. This is
a fact, not an assumption. The specs already allow for it: plain HTTP on the local network
needs the `Secure` cookie switch off and the computer's address in the allowed origins
(`04-accounts-and-ownership.md` §4), and it limits how many streams one browser keeps open
(`05-campaign-room.md` §8.5). One existing setting matters as well. `BIND_ADDR` defaults to
`127.0.0.1:8080`, which only the host computer can reach, so phones need it set to the
computer's network address or to `0.0.0.0:8080`. Nothing has been built or run on a Mac.

---

## 3. The order, and why

```
1 Accounts ──► 2 Campaign room ──► 3 Live sheet ──► 4 Roll recording ──► 5 Sanity
     │                                                      ├──────────► 6 Skill improvement
     │                                                      └──────────► 7 Chase tracker
     └──► A Shareable sheet

B Scenario format: parser and diagram need nothing; the in-app viewer needs 2;
                   one-tap rolls from a story node need 4.
```

Accounts come first because every later feature asks "who is this and may they do that".
The campaign comes second because Keeper and Player are roles inside a campaign, not global
facts about a person. The live sheet comes third because the tracker features all write to the
values it displays. Roll recording comes fourth because sanity checks, improvement marks and
chase obstacles are all rolls with a consequence attached.

---

## 4. Features

Each feature lists what it delivers, what it adds to the data model, the smallest slice worth
building first, and the open questions in `90-backend-implications.md` §E that the feature
depends on. Question numbers refer to that section. Each feature's spec picks a default answer
for the questions it needs, or leaves the subject out of the first version, so none of them
stops work from starting. They are answers to confirm.

### 4.1 Accounts and ownership

**Delivers.** Sign-up, sign-in, sign-out. `characters.owner_id` is filled in. Every character
route checks ownership. CORS stops being `permissive()`.

**Data model.** A `users` table and a server-side `sessions` table keyed by a random token held
in an `HttpOnly` cookie. `characters.owner_id` gets its foreign key. The `TODO(auth)` comment in
`0001_init.sql` marks the spot.

**Smallest slice.** Username, password (hashed with Argon2), cookie session, and an ownership
check on the four existing routes that take a character's id. The fifth, which creates a
character, sets the owner.

**Drafts before sign-in.** The signup wizard promises a finished investigator in under two
minutes. Asking for a password first works against that. Recommendation: the first visit creates
a guest account silently, so the draft has an owner from the start, and the wizard's last step
asks the guest to choose a username and password. The full design is in
`04-accounts-and-ownership.md`.

**Decision needed.** How players prove who they are: question 128.

### 4.2 Campaign as a room

**Delivers.** The Keeper creates a campaign and gets a short join code. A player enters the code,
picks one of their finalized investigators, and is in. The Keeper sees the roster. Everyone in
the room sees who is connected.

**Data model.** `campaigns`, `campaign_memberships (campaign_id, user_id, role)` as in
`90-backend-implications.md` §A.6, and `campaign_characters (campaign_id, character_id)`. The
join code is a column on `campaigns` that the Keeper can regenerate.

**Smallest slice.** Create, join by code, list members. No real-time yet.

**Real-time.** The room needs the server to push changes to phones. Recommendation:
Server-Sent Events for server-to-phone pushes and ordinary POST requests for phone-to-server
actions. SSE reconnects by itself when a phone wakes up, and it avoids the two-way protocol
design that WebSockets need. `30-authority-visibility-and-event-log.md` §6.4 gives the rules
that matter either way: one channel per campaign, and the server filters what each viewer is
sent, so a player's phone never receives Keeper-only data.

**Decisions needed.** Whether an investigator can be in more than one campaign: question 129.
This also touches question 108.

### 4.3 Live sheet on the phone

**Delivers.** The player's home screen during play: characteristics, skills with their half and
fifth values, and the four numbers that change (HP, Sanity, Luck, Magic Points). The Keeper sees
every investigator's sheet in the room.

**The constraint that shapes this.** A finalized character's `sheet` column is frozen by design.
The route handlers refuse any change to a finalized character (`guard_draft` in
`routes/characters.rs`), and the database only checks that a finalized row has a sheet. Play
must not edit the sheet. Current values need their own home.

**Data model.** Recommendation, simpler than the full event-sourced design in the research docs:

- `play_events`: an append-only log per campaign. Each row says who did what to which
  investigator and why (damage, healing, sanity loss, luck spend, Keeper correction).
- `character_state`: one row per investigator holding the current values. It is updated in the
  same transaction that appends the event.

This keeps a full history, which the sanity tracker and "undo the last thing" both need. It
leaves out snapshots, per-stream sequence numbers and replay, which
`30-authority-visibility-and-event-log.md` §5 describes for a larger system. Question 130 records
this as a choice to confirm.

**Who may change what.** `30-authority-visibility-and-event-log.md` §1.4 already has the table.
The short version: the Keeper applies damage and sanity loss, the player spends their own Luck
and Magic Points, and nobody edits derived values.

**Smallest slice.** Read-only live sheet, plus Keeper buttons for "apply damage" and "heal".

**Decision needed.** The front-end stack. See §5.

### 4.4 Percentile roll recording

**Delivers.** The player taps a skill, rolls real dice, and types the number. The app shows
regular, hard or extreme success, critical or fumble, and the room sees the result. The Keeper
can ask one player or the whole room for a roll.

**Data model.** A `rolls` table, cut down from the `Roll` aggregate in
`90-backend-implications.md` §A.3: the investigator, the skill or characteristic, the rating at
the time, the difficulty, the d100 value, the computed level, the dice source and who declared
it, and whether a bonus or penalty die was used. The thresholds are stored on the row so that a
later skill change cannot re-grade an old roll.

**Smallest slice.** Declared d100 against a skill at regular difficulty, level computed, result
pushed to the room. Then, in this order: difficulty, bonus and penalty dice as recorded counts
(the player resolves them with real dice and types the final number), Luck spend, pushed rolls.

**What is left out.** The request, roll, mutate, freeze lifecycle in
`30-authority-visibility-and-event-log.md` §2. With physical dice at one table, the number is
final when it is entered. A Luck spend or a push is a follow-up action recorded against the roll,
and the Keeper can void a roll. Blind and concealed rolls are also left out.

**Open questions to confirm.** 1 (fumble threshold basis), 2 (is 01 always a success),
6 (opposed roll model, only if opposed rolls are in the slice), 8 (Luck spend policy).

### 4.5 Sanity tracker

**Delivers.** The Keeper calls a sanity check for one investigator or the whole room and enters
the two loss amounts. Each player types their d100 and their loss roll. The app applies the loss,
keeps the running total for the game day, and tells the Keeper when a threshold is crossed. Each
investigator has a sanity history.

**Data model.** Sanity losses are `play_events` rows. The day's running loss and limit are two
columns on `character_state`. Insanity states are rows in `character_conditions`. Rules are in
`15-sanity.md`; the entity sketch is `SanityCheck` and `SanLossEvent` in
`90-backend-implications.md` §A.4.

**Smallest slice.** One check, one investigator, loss applied, history shown.

**Content.** The tables for bouts of madness, phobias and manias ship empty, as the project rules
require. The Keeper types the result.

**Open questions to confirm.** 65 (threshold basis), 67 (what a game day is and what resets
it), 71 (one check for many investigators).

### 4.6 Skill improvement between scenarios

**Delivers.** A successful recorded roll marks the skill. The Keeper can add or remove a mark.
When the Keeper starts the improvement phase, each player sees their marked skills, rolls for
each one, and types the results. Gains are saved and the marks are cleared.

**Data model.** A mark is a boolean per skill per investigator with the id of the roll that
caused it, as `30-authority-visibility-and-event-log.md` §2.5 requires. Gains go into a
`skill_growth` ledger beside the frozen sheet, so the sheet shown is the frozen sheet plus the
ledger.

**When the mark is decided.** Feature 4.4 has no freeze step, so a roll can change after it is
entered. The mark is decided from the natural roll, before any Luck, so a later Luck spend does
not change it. It is withdrawn if the Keeper voids the roll. Storing the roll id on the mark is
what makes the withdrawal possible. The full rule is in `09-skill-improvement.md` §3.

**Smallest slice.** Automatic mark on success, Keeper toggle, and the improvement phase for one
investigator.

**Open questions to confirm.** 12 (95 or 96), 13 (does a bonus die forfeit the mark),
20 (when a mark is withdrawn), 21 (whole party or one investigator at a time).

### 4.7 Chase tracker

**Delivers.** The Keeper lays out locations in a row, puts hazards and barriers between them, and
places each participant. Each round the tracker shows whose turn it is and how many movement
actions they have. Players see their own position on their phone.

**Data model.** `ChaseState`, `ChaseLocation`, `ChaseObstacle` and `ChaseParticipant` in
`90-backend-implications.md` §A.5. Rules are in `17-chases.md`.

**Smallest slice.** Foot chase, two sides, locations and participants only. Then obstacles.
Vehicles come after that and are not in `10-chase-tracker.md`.

**Open questions to confirm.** 82 (when is a quarry clear), 84 (more than two sides),
87 (what happens when a pursuer catches up), 116 (whether a chase is a feature of its own in
the first version).

### 4.A Shareable sheet

**Delivers.** The owner creates a link. Anyone with the link sees a read-only sheet. The owner
can turn the link off. A print stylesheet gives a paper copy in our own layout.

**Data model.** `share_links (token_hash, character_id, created_by, revoked_at)`. The page shows
the sheet and leaves out the account, the campaign and the investigator's mental state.

**Smallest slice.** Link to the frozen sheet. Live values come once 4.3 exists.

**Constraint.** The print layout must be our own design. Chaosium's sheet layout is trade dress
and may not be imitated (`21-licensing-and-ip.md` §2).

### 4.B Scenario format

See `03-scenario-format.md`. The parser and the diagram export depend on nothing else in this
document, so they can be written at any time.

---

## 5. Two decisions that cut across everything

### 5.1 Front-end stack

The prototype is a single HTML file and is declared throwaway. The phone sheet is the first
feature that needs a real front end, so the choice cannot wait past feature 3. The options:

| Option | For | Against |
|---|---|---|
| **Leptos** (Rust compiled to WebAssembly, integrates with axum) | One language across the project. The pure rules modules are shared directly, as the prototype already proves. Fits Rust as the single learning track. | Slower to iterate on visual design than a JavaScript framework. Smaller ecosystem of ready-made components. |
| Server-rendered HTML from axum with a small amount of JavaScript | Least new technology. Works well on weak phone connections. | Live updates and the chase tracker get awkward. |
| A TypeScript single-page app (Svelte or React) | Fastest UI iteration, largest ecosystem. | A second language and toolchain, outside the Rust track. The rules logic is either duplicated or loaded as WebAssembly. |

Recommendation: Leptos. Question 131.

Whatever the stack, the app should stay a web page that a browser opens. The fan policy does not
allow distribution through app stores (`21-licensing-and-ip.md` §2).

### 5.2 Art direction

**Decided by the owner on 2026-12-24: Style A.** The reference is the owner's design artifact
"Investigator Sheet Style Studies". Style A is its 1-bit pixel style. It uses two colours, bone
`#e8e2d4` on near-black `#0b0b0c`, and the DotGothic16 typeface. Panels are drawn as windows
with a striped title bar and a hard offset shadow. Emphasis comes from swapping the two colours.

On a wide screen the player's sheet follows the board "Style A desktop · full investigator
record". On a phone the sheet is inspired by that same board, as the owner asked on 2026-12-24.
`12-screens.md` §2.4 proposes how: the board's windows stacked in one column. The Keeper's
screens use the same style. The tabs and the flows in `12-screens.md` do not change.
Style A decides how those screens look.

The decision covers the investigator sheet and the Keeper's screens. The signup wizard boards
in the studies are labelled A × B, which adds one red, `#a3161e`, to Style A. Nothing here
changes them. Whether the wizard keeps that red is the owner's call.

Two constraints still apply. All artwork must be original. The look must not imitate Chaosium's
art style, fonts or page templates, because the fan policy names that as prohibited
(`21-licensing-and-ip.md` §2). The style studies state their own sources: every image is drawn
in code or adapted from a public-domain print, and no character, panel or logo is copied from
the works they take cues from.

Midjourney's Terms of Service and Community Guidelines, as a web search summarised them on
2026-12-24, say that it offers no public API and forbids automated use. So the app cannot call
it. Images made there by hand could be reduced to two colours and added to the repo. The
studies' own art generator already draws each portrait in code from a seed, so portraits do not
need an image generator. Whether AI-made images are acceptable under the fan policy is not
recorded yet.

Portrait upload is listed as out of scope in `01-signup-wizard-spec.md` §10. If investigator
portraits are part of the art plan, that line changes and the work belongs with feature 3.
Question 132.

---

## 6. Parked: the fan-policy notice

In plain terms: Call of Cthulhu belongs to Chaosium. Chaosium lets fans publish free tools that
use the game's name and rules terms, on the condition that the tool shows one fixed paragraph
saying it is unofficial and free. That paragraph is the fan-policy notice, and its text is in
`21-licensing-and-ip.md` §2.

It is parked, not dropped. The project rules say it must be shown before the app is hosted
(`CLAUDE.md`, and `21-licensing-and-ip.md` §2). Players reaching the app from their own phones
means it is hosted somewhere, so the notice is likely to be needed when feature 2 or 3 goes
live, not at the end. It is cheap: the prototype already shows it under "About this page", and
the real front end can copy that.

---

## 7. What this roadmap leaves out of the research design

The research docs describe a tracker for many tables with remote players, secret rolls and full
undo. This roadmap assumes one table, in person, with real dice. It therefore leaves out, for
now: Co-Keeper and Spectator roles, the roll lifecycle with a freeze step, blind and concealed
rolls, commit-reveal dice auditing, per-field reveal flags, event replay and snapshots, the game
clock and the timer queue, and combat. Writing every play change to `play_events` from the start
is what keeps these open: the history they need will exist. Adding them will still mean new
tables and some reshaping of the ones above.

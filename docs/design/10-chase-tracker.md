# Chase Tracker — Design Spec (draft)

**Status:** draft for review, 2026-12-24. Nothing here is built. This is feature 7 in
`02-feature-roadmap.md`. It needs `07-roll-recording.md` first.

A chase in this game is a row of locations with obstacles between them. Each round, everyone
gets a number of movement actions that depends on how fast they are compared with the slowest
person in the chase. The bookkeeping is heavy enough on paper that Keepers avoid chases. The
tracker does the bookkeeping and leaves the decisions to the Keeper.

The mechanics are in `17-chases.md`.

---

## 1. Goals and limits

**In the first version**

- A chase on foot with two sides: pursuers and quarry.
- A track of named locations with at most one obstacle between each pair.
- Participants who are investigators, and participants the Keeper makes up on the spot.
- The speed roll, the check on who is in the chase at all, starting positions, movement actions
  per round, and turn order.
- Hazards and barriers, with the cautious approach.
- The Keeper ending the chase and saying how it ended.

Open question 116 asks whether a chase is a feature of its own in the first version. This spec
answers yes, with that list as its scope.

**Left out**

- Vehicles, and everything that comes with them: collisions, Build, passengers
  (`17-chases.md` §10).
- Breaking a barrier down by damage.
- Participants creating hazards for those behind them, and random obstacles.
- More than two sides (open question 84).
- Fighting during a chase beyond "this costs one movement action". There is no combat tracker.
- Acting earlier for a readied firearm, and choosing to act later in the round
  (`17-chases.md` §6). The Keeper can take a turn for anyone out of order, which covers both.
- A map. Locations are an ordered list. A later map feature can give each one a position.

---

## 2. Who is in a chase

The thing chasing the investigators is almost never another investigator, and the app has no
non-player characters. So a chase participant is one of two kinds.

- **An investigator** attached to the campaign. Its MOV and DEX come from the frozen sheet, and
  its rolls go through `07-roll-recording.md`.
- **An extra**, made by the Keeper inside this chase: a name, a MOV, a DEX, and one rating to
  roll against. It exists only in the chase. The Keeper rolls for it and types the number.

Extras are deliberately thin. A proper non-player character with a full sheet is a larger feature
and is not needed to run a chase.

---

## 3. Data

```sql
CREATE TABLE chases (
    id           UUID PRIMARY KEY,
    campaign_id  UUID        NOT NULL REFERENCES campaigns (id),
    name         TEXT        NOT NULL,
    status       TEXT        NOT NULL DEFAULT 'setup',   -- 'setup' | 'running' | 'ended'
    round        INTEGER     NOT NULL DEFAULT 0,
    starting_gap INTEGER     NOT NULL DEFAULT 2,
    ended_reason TEXT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Goes up with every change, like character_state.version.
    version      INTEGER     NOT NULL DEFAULT 0
);

CREATE TABLE chase_locations (
    id       UUID PRIMARY KEY,
    chase_id UUID    NOT NULL REFERENCES chases (id) ON DELETE CASCADE,
    -- Order along the track. Spaced out (10, 20, 30) so one can be inserted mid-chase.
    position INTEGER NOT NULL,
    name     TEXT    NOT NULL,
    UNIQUE (chase_id, position)
);

-- An obstacle sits between a location and the next one, not on a location.
CREATE TABLE chase_obstacles (
    id                UUID PRIMARY KEY,
    chase_id          UUID    NOT NULL REFERENCES chases (id) ON DELETE CASCADE,
    after_location_id UUID    NOT NULL UNIQUE REFERENCES chase_locations (id) ON DELETE CASCADE,
    kind              TEXT    NOT NULL,        -- 'hazard' | 'barrier'
    name              TEXT    NOT NULL,
    subject_kind      TEXT    NOT NULL,        -- what to roll: 'skill' | 'characteristic'
    subject_id        TEXT    NOT NULL,
    difficulty        TEXT    NOT NULL DEFAULT 'regular',
    failure_note      TEXT,                    -- for example "1D3 damage from the fall"
    visible           BOOLEAN NOT NULL DEFAULT TRUE
);

CREATE TABLE chase_participants (
    id                UUID PRIMARY KEY,
    chase_id          UUID    NOT NULL REFERENCES chases (id) ON DELETE CASCADE,
    character_id      UUID    REFERENCES characters (id),   -- NULL for an extra
    name              TEXT    NOT NULL,
    side              TEXT    NOT NULL,        -- 'pursuer' | 'quarry'
    base_mov          INTEGER NOT NULL,
    dex               INTEGER NOT NULL,
    extra_rating      INTEGER,                 -- an extra's one rating; NULL for an investigator
    speed_roll_id     UUID    REFERENCES rolls (id),   -- an investigator's speed roll
    speed_adjustment  INTEGER,                 -- -1, 0 or +1; NULL until it is settled
    -- An obstacle roll that has been made and not yet acted on. See section 5.
    pending_roll_id   UUID    REFERENCES rolls (id),
    location_id       UUID    REFERENCES chase_locations (id),
    actions_remaining INTEGER NOT NULL DEFAULT 0,   -- can be negative
    bonus_dice        INTEGER NOT NULL DEFAULT 0,   -- bought for the next obstacle; 0 to 2
    -- 'active' | 'escaped' | 'too_slow' | 'caught' | 'out'
    status            TEXT    NOT NULL DEFAULT 'active',
    UNIQUE (chase_id, character_id)
);
```

An obstacle belongs to the gap after a location. `17-chases.md` §13 explains why: a participant
who starts beyond the obstacle must not meet it.

Each change also appends a row to `play_events`, so there is a log of the chase.

---

## 4. The rules as pure functions

Each of these is arithmetic on a few numbers. None needs a database, and together they are most
of the feature.

**Speed adjustment** (`17-chases.md` §2). An extreme success or a critical gives +1. A regular or
hard success gives 0. A failure or a fumble gives −1. Adjusted MOV is base MOV plus this, for the
whole chase. An investigator's speed roll is a CON roll.

**Who is in the chase** (`17-chases.md` §3). A quarry whose adjusted MOV is strictly greater than
every pursuer's escapes before the chase begins. A pursuer whose adjusted MOV is strictly less
than every quarry's is too slow and drops out. Equal MOV means the chase is on. The Keeper can
put either kind back in by hand.

**Starting positions** (`17-chases.md` §5). The slowest pursuer stands at the start of the track.
Each other pursuer stands as many locations ahead as their adjusted MOV exceeds the slowest
pursuer's. The slowest quarry stands `starting_gap` locations ahead of the slowest pursuer, and
each other quarry is placed ahead of that by the same rule. The Keeper can move anyone before
starting.

The research doc says two things here. Its prose measures the gap from the **lead** pursuer, and
its formula measures it from the **slowest**. They agree when the pursuers share a MOV. When the
pursuers are two or more apart, the formula can start a fast pursuer level with the quarry. This
spec follows the formula, because it is the one that can be computed. Open question 149.

**Movement actions each round** (`17-chases.md` §4). Take the lowest adjusted MOV among
participants still in the chase. Each participant's allowance is their adjusted MOV minus that
lowest value, plus 1. The slowest gets exactly 1.

**Refill at the start of a round.** Add the allowance to what is left and cap the result at the
allowance. A participant who ended the last round at −2 with an allowance of 3 starts the next
with 1.

**The allowance depends on who is in the chase.** When someone drops out, the lowest MOV can
change and with it everyone's allowance. It is worked out from the current roster every time and
is never stored.

**Whose turn** (`17-chases.md` §6). The active participant is the one with the highest DEX who
still has at least one action left. That rule alone gives faster participants several turns in a
round. A tie on DEX is the Keeper's choice. The rules break a tie by the higher combat skill. An
extra has no skills, and the app cannot tell which of an investigator's combat skills is the
relevant one. Open question 151.

**Crossing a gap.** Moving to the next location costs 1 action. If the gap holds an obstacle, the
participant rolls first.

| Obstacle | Roll succeeds | Roll fails |
|---|---|---|
| Hazard | Move on. | **Move on anyway**, and lose a further 1D3 actions. The count can go below 0. |
| Barrier | Move on. | **Do not move.** Actions drop to 0 if they were above it. Try again next round. |

**The cautious approach** (`17-chases.md` §8). Before an obstacle roll, a participant can spend 1
action for one bonus die, up to two. Another participant on the same side can spend 1 of their
own actions to give one, under the same limit of two in total. The dice are used up by the next
obstacle roll. Whether dice not used carry further is open question 83. Here they do not.

---

## 5. Running a chase

**Setup.** The Keeper names the chase, lays out locations and obstacles, and adds participants.
For an investigator the server fills in MOV and DEX. For an extra the Keeper types them.

**Speed rolls.** The Keeper asks for them from the chase screen, and each player's phone shows a
prompt. The answer goes to the chase's own speed-roll route, which records an ordinary CON roll
in the `rolls` table of `07-roll-recording.md` and keeps its id on the participant. For an
extra the Keeper types a d100 and the server grades it against the extra's rating, which
settles that extra's adjustment at once. The difficulty is regular unless the Keeper asks for
a harder one, when the ground, a wound or a load calls for it (`17-chases.md` §2).

**Chase rolls and Luck.** A chase roll cannot be pushed (`17-chases.md` §13), so it is recorded
with `allow_push` off. Luck can be spent on it like any skill roll. That creates a trap: Luck is
spent after the result is seen, so the chase must not act on a roll while the player can still
change it. Two rules deal with this.

- **The speed roll is read when the chase starts**, not when it is rolled. Until then the player
  can spend Luck on it. The start step takes each roll's level as it then stands, sets the
  adjustment, and turns `allow_luck` off on the roll.
- **An obstacle roll is made in one step and acted on in a second.** The first records the roll
  and shows the player the result with their choices. The second, which the player confirms,
  applies the result as it then stands and turns `allow_luck` off. Between the two, the
  participant's `pending_roll_id` holds the roll and they can do nothing else.

Forbidding Luck on chase rolls would remove both rules and the second step. That choice is open
question 148.

**Extras have no Luck and no second step.** The Keeper's move for an extra carries the d100, and
the server grades it against the extra's rating and applies it at once. An extra's rolls are not
stored in `rolls`, which is for investigators. They are recorded in the chase's events.

**Start.** The server settles the speed adjustments, works out who is in the chase, places
everyone and begins round 1. The Keeper can still move anyone by hand before the first turn is
taken. Starting is refused while another chase in the same campaign is running.

**Each turn.** The Keeper's screen shows whose turn it is and how many actions they have. A
player whose investigator is up sees the same on their phone, with the actions they can take:

- **Move on.** If there is an obstacle, the phone asks for the roll, shows the result, and
  waits for the player to accept it or spend Luck.
- **Be cautious.** Spend an action for a bonus die on the next obstacle.
- **Help.** Spend an action to give a bonus die to someone on the same side.
- **Do something else.** Spend one or more actions on anything the Keeper allows, with a note:
  attack, shoot, pick a lock.
- **Stop.** Give up the remaining actions for this round.

The Keeper can take any of these on behalf of any participant, and always does so for extras.

**The lost actions on a failed hazard** are a 1D3. The player rolls it and types 1, 2 or 3, or
the server rolls.

**Harm from a failed obstacle.** The obstacle's failure note is shown to the Keeper when a roll
fails. The chase applies no damage itself. The Keeper uses the damage command from
`06-live-sheet-and-play-state.md` §4, and sets a participant who can no longer run to `out`.

**End of round.** When nobody has an action left, the Keeper starts the next round and the server
refills everyone.

**Changes by hand.** The Keeper can move a participant to any location, set anyone's actions,
change a status, add or remove an obstacle, and insert a location, at any time. The rules cover
the usual cases. A chase always produces a case they do not cover.

**Ending.** A pursuer in the same location as a quarry is shown as "caught up", because that is
when a fight or a grapple becomes possible. It does not end the chase. The rules give no number
for when a quarry has got away (`17-chases.md` §12), so the Keeper ends the chase and picks or
types the reason. Open questions 82 and 87.

---

## 6. Who sees what

| Data | Keeper | Players |
|---|---|---|
| The track and the names of locations | yes | yes |
| Where every participant is | yes | yes |
| An obstacle marked visible: its name, and what to roll | yes | yes |
| An obstacle marked hidden | yes | no, until someone reaches it or the Keeper reveals it |
| Actions remaining | everyone's | their own investigator's |
| An extra's MOV, DEX and rating | yes | no |

Players see where their pursuers are. That is the point of a chase. They do not see how fast the
thing behind them is.

**Live messages:** `chase.updated` to everyone with the public view, and to the Keeper with the
full one. Both carry the chase's `version`. A running chase appears in every member's pending
list (`07-roll-recording.md` §7), so a phone that reconnects goes back to the chase screen.

---

## 7. Endpoints

All paths start with `/campaigns/:id/chases`.

| Method and path | Who | What it does |
|---|---|---|
| `POST` | Keeper | Creates a chase in setup. |
| `GET /:chaseId` | member | The chase, filtered as in §6. |
| `POST /:chaseId/locations`, `PATCH /:chaseId/locations/:locationId`, `DELETE /:chaseId/locations/:locationId` | Keeper | Edit the track. |
| `POST /:chaseId/obstacles`, `PATCH /:chaseId/obstacles/:obstacleId`, `DELETE /:chaseId/obstacles/:obstacleId` | Keeper | Edit obstacles. |
| `POST /:chaseId/participants`, `PATCH /:chaseId/participants/:pid`, `DELETE /:chaseId/participants/:pid` | Keeper | Add an investigator or an extra, or change one by hand. |
| `POST /:chaseId/participants/:pid/speed-roll` | owner or Keeper | Records the speed roll. For an extra, also sets the adjustment. |
| `POST /:chaseId/start` | Keeper | Settles the adjustments, decides who is in, places everyone, begins round 1. Refused while a speed roll is missing. |
| `POST /:chaseId/participants/:pid/move` | owner or Keeper | With no obstacle ahead, crosses the gap. With one, records the obstacle roll and leaves it pending. |
| `POST /:chaseId/participants/:pid/move/resolve` | owner or Keeper | Applies the pending roll as it stands. Carries the 1D3 on a failed hazard. |
| `POST /:chaseId/participants/:pid/cautious` | owner or Keeper | One action for one bonus die. |
| `POST /:chaseId/participants/:pid/help` | owner or Keeper | Body `targetId`. One action to give a bonus die. |
| `POST /:chaseId/participants/:pid/spend` | owner or Keeper | Body `actions`, `note`. |
| `POST /:chaseId/participants/:pid/stop` | owner or Keeper | Gives up the rest of the round. |
| `POST /:chaseId/next-round` | Keeper | Refills everyone. |
| `POST /:chaseId/end` | Keeper | Body `reason`. |

A player's action is refused unless it is their investigator's turn. The Keeper's is not.

---

## 8. Behaviours to test

**Pure**

- An extreme success gives +1, a hard success 0, a failure −1, and a fumble −1.
- A quarry with MOV 9 against pursuers at 8 and 7 escapes. A quarry at 8 does not.
- A pursuer with MOV 6 against quarry at 7 and 8 is too slow. A pursuer at 7 is not.
- With adjusted MOVs of 7, 8 and 10, the allowances are 1, 2 and 4.
- When the participant at 7 drops out, the allowances become 1 and 3.
- A participant at −2 with an allowance of 3 refills to 1. One at 0 refills to 3. One at 2 with
  an allowance of 3 refills to 3, not 5.
- Pursuers at 8 and 9 and quarry at 8 and 9, with a gap of 2, start at positions 0 and 1 for the
  pursuers and 2 and 3 for the quarry.
- The active participant is the highest DEX among those with an action left. A participant with
  0 or fewer actions is never active.
- A failed hazard with 1 action left and a 3 on the D3 moves the participant on and leaves −3.
- A failed barrier leaves the participant where they were, with 0 actions.
- A third bonus die is refused.

**With a database**

- A player cannot move another player's investigator, or their own out of turn.
- The Keeper can move anyone at any time.
- An obstacle before a participant's starting location is never met by them.
- A hidden obstacle is absent from a player's view and present in the Keeper's.
- A player's view never contains an extra's MOV.
- Bonus dice are gone after the obstacle roll they were bought for.
- Two move requests for the same participant sent at the same moment move them once.
- A failed barrier roll, then Luck spent to pass it, then resolve: the participant moves on.
- A participant with a pending roll can take no other action until it is resolved.
- Luck cannot be spent on an obstacle roll after it is resolved, or on a speed roll after the
  chase has started.
- Luck spent on a speed roll before the start changes the adjustment the start step sets.

---

## 9. Order of work

1. The pure functions in §4 and their tests. This is most of the rules and needs nothing else.
2. The tables, and setup: track, obstacles, participants. A chase can be laid out and looked at.
3. Speed rolls, the start step, and starting positions.
4. Rounds and turns with plain moves and no obstacles.
5. Hazards and barriers, with the obstacle roll made in one step and applied in a second.
6. The cautious approach and help.
7. The player's view on the phone, and `chase.updated`.
8. Changes by hand, hidden obstacles, and ending.

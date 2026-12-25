# Live Sheet and Play State — Design Spec (draft)

**Status:** draft for review, 2026-12-24. Nothing here is built. This is feature 3 in
`02-feature-roadmap.md`. It needs `05-campaign-room.md` first.

The phone replaces the paper sheet. That means it has to show the numbers that never change in a
session, such as skills and characteristics, and the four that change all the time: hit points,
magic points, Sanity and Luck. This spec says where the changing numbers live, who may change
them, and how every change is recorded.

It assumes the answer to open question 130 is "a lightweight log is enough".

---

## 1. Three layers

| Layer | What it holds | When it changes | Where it lives |
|---|---|---|---|
| **Frozen sheet** | Characteristics, skill values, starting Sanity and Luck, maximum hit points. | Never, after finalize. | `characters.sheet`, already built. |
| **Growth** | Permanent gains: skill improvement, Keeper awards. | Between scenarios. | Added in `09-skill-improvement.md`. |
| **Play state** | Current HP, MP, Sanity and Luck, and conditions such as a major wound. | During play. | New, in this spec. |

The live sheet a phone shows is these three combined. It is computed on read, in the same way
that a draft sheet is computed from answers today. Nothing writes to the frozen sheet.

---

## 2. Data

```sql
-- One row per investigator: the numbers as they stand right now.
CREATE TABLE character_state (
    character_id UUID PRIMARY KEY REFERENCES characters (id),
    hp           INTEGER     NOT NULL,
    mp           INTEGER     NOT NULL,
    san          INTEGER     NOT NULL,
    luck         INTEGER     NOT NULL,
    -- Goes up by one with every change. Lets a phone ignore news that is older than what it has.
    version      INTEGER     NOT NULL DEFAULT 0,
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT character_state_floor CHECK (hp >= 0 AND mp >= 0 AND san >= 0 AND luck >= 0),
    CONSTRAINT character_state_luck_cap CHECK (luck <= 99)
);

-- Everything that happened, in order. Rows are added and never changed, with one exception:
-- voided_by is filled in when the Keeper undoes an event.
CREATE TABLE play_events (
    id            BIGSERIAL PRIMARY KEY,
    campaign_id   UUID        NOT NULL REFERENCES campaigns (id),
    -- NULL for an event about the campaign as a whole.
    character_id  UUID        REFERENCES characters (id),
    actor_user_id UUID        NOT NULL REFERENCES users (id),
    kind          TEXT        NOT NULL,
    payload       JSONB       NOT NULL,
    -- The event that led to this one, such as the roll behind a Luck spend.
    caused_by     BIGINT      REFERENCES play_events (id),
    voided_by     BIGINT      REFERENCES play_events (id),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX play_events_character_idx ON play_events (character_id, id);
CREATE INDEX play_events_campaign_idx  ON play_events (campaign_id, id);

-- Conditions that last: a major wound, unconsciousness, dying, death.
CREATE TABLE character_conditions (
    id               BIGSERIAL PRIMARY KEY,
    character_id     UUID   NOT NULL REFERENCES characters (id),
    key              TEXT   NOT NULL,
    started_by_event BIGINT NOT NULL REFERENCES play_events (id),
    -- NULL while the condition holds.
    ended_by_event   BIGINT REFERENCES play_events (id),
    note             TEXT
);

-- An investigator has a given condition at most once at a time.
CREATE UNIQUE INDEX character_conditions_one_open ON character_conditions (character_id, key)
    WHERE ended_by_event IS NULL;
```

**Starting a condition that is already open does nothing.** The unique index would refuse a
second row, so the code checks first and moves on.

**The state row is keyed by investigator, not by campaign.** With one campaign at a time (open
question 129), an investigator who leaves one campaign for another arrives with the wounds and
Sanity they left with, which is what a player would expect. If question 129 goes the other way,
the key becomes `(campaign_id, character_id)`.

**When the row is created.** The first time an investigator is attached to a campaign, with
values taken from the frozen sheet: `hp` from `derived.hitPoints`, `mp` from
`derived.magicPoints`, `san` from `derived.sanity`, `luck` from `derived.luck`.

`derived.luck` is optional in `projection.rs`, because a draft may not have rolled Luck yet. A
finalized sheet always has it: the finalize handler refuses a sheet that is not ready, and a
missing Luck roll makes it not ready. Only a finalized investigator can be attached, so the
value is there. If it ever is not, attaching should fail with an error and not write a 0.

**Maximums are not stored.** Maximum HP and MP come from the frozen sheet. Maximum Sanity is 99
minus the Cthulhu Mythos skill (`15-sanity.md`). Each is worked out on read. Cthulhu Mythos is not
in the starter pack. It is a play-only skill that starts at 0 and rises only by a Keeper award
(`09-skill-improvement.md` §3.4), so the maximum is 99 until the first award. `15-sanity.md`
suggests storing maximum Sanity so the Keeper can override it. That can wait until there is a
case for it.

---

## 3. The rule every change follows

**One transaction does three things: lock the state row, append the event, update the state.**

This is the same shape as `mutate_answers` in `db.rs`, which locks the character row, edits and
writes. The lock means two phones acting at the same moment cannot lose each other's change. The
event and the state are written together, so the log and the current numbers cannot disagree.

After the transaction commits, the handler publishes to the room (`05-campaign-room.md` §8).

**Every event records what it changed.** The payload holds the value before and the value after
for each number it touched.

```jsonc
{
  "kind": "damage.applied",
  "payload": {
    "amount": 6,
    "note": "fell through the stairs",
    "majorWound": true,
    "changes": { "hp": { "before": 11, "after": 5 } },
    "conditionsStarted": ["major_wound", "prone"]
  }
}
```

Storing before and after is what makes undo simple (§6) and what lets a history screen say
"11 → 5" without replaying anything.

---

## 4. Commands

Nobody writes a number directly. A client sends a command that says what happened, and the server
works out the numbers. This follows the authority table in
`30-authority-visibility-and-event-log.md` §1.4: a player never sets their own hit points, and
Luck can only go down by being spent.

All paths below start with `/campaigns/:id/investigators/:characterId`.

Every route under that prefix, in this spec and the later ones, answers 404 unless the
investigator is attached to that campaign right now. One consequence is worth knowing: an owner
whose investigator is in no campaign sees the frozen sheet through `GET /characters/:id` and has
no route to the current numbers or the history. That is acceptable while the numbers only change
inside a campaign. A read-only route outside a campaign can be added when someone misses it.

| Command | Who | Body | Effect |
|---|---|---|---|
| `POST …/damage` | Keeper | `amount`, `note?` | §5. |
| `POST …/healing` | Keeper | `amount`, `note?` | Raises HP, never above the maximum. Ends `unconscious` if HP rises above 0 and the investigator is not dying. |
| `POST …/magic-points/spend` | owner or Keeper | `amount`, `note?` | Lowers MP. Refused if `amount` is more than current MP. |
| `POST …/magic-points/restore` | Keeper | `amount` | Raises MP, never above the maximum. |
| `POST …/luck/award` | Keeper | `amount`, `note?` | Raises Luck, never above 99. |
| `POST …/conditions` | Keeper | `key`, `note?` | Starts a condition by hand. |
| `DELETE …/conditions/:key` | Keeper | | Ends a condition by hand. |
| `POST …/correction` | Keeper | `field`, `value`, `reason` | Sets one current number outright. For mistakes and house rulings. |

Three kinds of change are absent because other specs own them. Spending Luck on a roll is in
`07-roll-recording.md`. Sanity loss is in `08-sanity-tracker.md`. Skill gains are in
`09-skill-improvement.md`.

**Magic points and hit points.** The rules let a caster pay past zero magic points with hit
points (`16-luck-magic-mp.md` §7.3). The first version does not automate that. The owner's spend
stops at zero, and the Keeper applies the rest as damage. Excess magic points above the maximum
are also left out.

**Time.** Magic points and hit points return over game time (`16-luck-magic-mp.md` §7.2,
`14-wounds-healing-death.md` §6). There is no game clock in this version, so nothing heals by
itself. The Keeper uses the healing and restore commands when time passes in the story.

---

## 5. Damage

The Keeper enters the damage after armour, as one number for one blow. The server does the rest,
in the order `14-wounds-healing-death.md` §1 gives.

1. **Instant death.** If the amount is at least the maximum HP, the investigator is dead. HP goes
   to 0 and the `dead` condition starts.
2. **Major wound.** Otherwise, if the amount is at least half the maximum HP, the `major_wound`
   and `prone` conditions start.
3. **Subtract.** HP goes down by the amount and stops at 0.
4. **At zero.** With a major wound, `dying` and `unconscious` start. Without one, only
   `unconscious` starts.

The two thresholds are measured against the **maximum**, and against **this one blow**. Two
blows of 3 against a maximum of 11 never add up to a major wound.

**The half.** For an odd maximum, the check is `amount * 2 >= max`, which avoids fractions. A
maximum of 11 needs a blow of 6. `14-wounds-healing-death.md` records this as a rounding question
that is not settled, so it should be one constant in one place.

**What the server does not do.** It does not roll or demand the CON roll that follows a major
wound, or the CON rolls of a dying investigator. It tells the Keeper that one is due, in the
response and in the message to the Keeper's screen. The Keeper calls for it at the table and
records the result with the condition commands. Timing those rolls needs combat rounds, which
this version does not have.

A major wound is a flag that stays after hit points recover. Only the Keeper ends it.

**Cases the list above does not settle**, from `14-wounds-healing-death.md` §10:

- **A second blow of major-wound size while the flag is set.** The flag does not stack, so no
  second condition starts. The investigator still falls prone and the Keeper is still told a CON
  roll is due.
- **Damage at 0 hit points.** It is recorded and the thresholds are still checked, so a blow the
  size of the maximum still kills. Hit points stay at 0.
- **Damage to a dead investigator** is refused. A correction or a void is the way back from a
  death entered by mistake.
- **A blow of exactly the maximum.** Step 1 says "at least", so it kills. The research doc
  notes that some summaries of the rules say "more than". It is one comparison in one place.
- **Luck on the CON roll.** If the player records that roll through the roll screen, Luck can be
  spent on it like any characteristic roll. The research doc calls whether a table allows that
  a house decision. This version has no setting for it. The Keeper who does not allow it says
  so at the table, or records the roll themself.

---

## 6. Undo

The Keeper can void an event: `POST /campaigns/:id/events/:eventId/void`.

**Only the latest change to a number can be voided.** An event can be voided if no later,
un-voided event for the same investigator changed any of the same numbers or the same
conditions. Under that rule, undoing is exact: put back every `before` value in the event's
`changes`, end the conditions it started, and reopen the ones it ended.

The test is per number, not per investigator. A damage entry changes `hp`. A roll recorded
afterwards changes nothing, and a Luck spend changes only `luck`, so neither stops the Keeper
from voiding the damage. A second damage entry does.

Voiding appends a new event of kind `event.voided` and sets `voided_by` on the original. Nothing
is deleted. To undo something further back, the Keeper voids the later events first or uses a
correction.

**Which events this route accepts.** Damage, healing, magic point spends and restores, Luck awards,
Sanity awards, conditions set or ended by hand, and corrections. Some events belong to something
larger and can only be undone through it, because undoing the event alone would leave the two out of
step:

| Event | Undone through |
|---|---|
| A roll, and the Luck spent on it | Voiding the roll (`07-roll-recording.md` §8). |
| A Sanity loss | Voiding that investigator's result in the check (`08-sanity-tracker.md` §6). |
| A skill gain | Not undone in this version. The Keeper makes an opposite award. |

This is deliberately much less than the cascading undo in
`30-authority-visibility-and-event-log.md` §5.5. It covers the common case at a table, which is
"I typed 16 and meant 6".

---

## 7. Reading the live sheet

`GET /campaigns/:id/investigators/:characterId`

For the owner and the Keeper:

```jsonc
{
  "characterId": "…",
  "version": 14,
  "sheet": { /* the frozen sheet, unchanged */ },
  "state": {
    "hp":   { "current": 5,  "max": 11 },
    "mp":   { "current": 12, "max": 12 },
    "san":  { "current": 55, "max": 99, "starting": 60 },
    "luck": { "current": 41 }
  },
  "conditions": [
    { "key": "major_wound", "note": "fell through the stairs" },
    { "key": "prone" }
  ]
}
```

For any other member, the same shape with `sheet` and `state` set to `null` and `conditions`
reduced to the ones anyone at a real table would see: `unconscious` and `dead`.

Two later specs add to this shape. `08-sanity-tracker.md` §5 adds the day's Sanity loss and
limit inside `san`. `09-skill-improvement.md` §6 adds a `skills` list with live values and
marks. `sheet` itself stays the frozen sheet throughout.

`GET /campaigns/:id/investigators/:characterId/events` returns that investigator's history,
newest first, for the owner and the Keeper.

`GET /campaigns/:id/events` returns the whole campaign's history, newest first, for the Keeper
only. It fills the feed on the Keeper's screen after a reload (`12-screens.md` §3.1). The index
on `(campaign_id, id)` in §2 is there for this read. Both history routes take a `before`
parameter holding an event id and return a page of older events, so a long campaign does not
send its whole log at once.

**Live messages**

| Type | Audience | Data |
|---|---|---|
| `state.changed` | the owner and the Keeper | `characterId`, `version`, the new `state` and `conditions`, and the event that caused it. |
| `investigator.status` | everyone | `characterId` and the visible conditions. Sent only when those change. |

A phone that receives `state.changed` with a `version` lower than the one it holds ignores it.

---

## 8. The phone screen

This section is about what the screen must do, not how it looks. The look follows the art
direction (`02-feature-roadmap.md` §5.2). How it is built waits on the front-end choice (open
question 131).

- **The four changing numbers are always on screen**, at the top, large enough to read at arm's
  length. They are what a player glances at most.
- **Skills are a list with a search box.** A paper sheet shows every skill at once because it
  cannot do anything else. A phone should show the investigator's best skills first and find any
  other in a few keystrokes.
- **Each skill shows three numbers**: the value, the half and the fifth. The frozen sheet
  already carries all three.
- **Tapping a skill starts a roll** (`07-roll-recording.md`). That is the main action of the
  whole app, so it should be one tap from the home screen.
- **Number entry uses the numeric keypad.** Typing a d100 result should never bring up the
  letter keyboard.
- **Tap targets are finger-sized**, about 44 CSS pixels at least.
- **The screen says when it is offline.** A phone that has lost its connection shows that
  plainly and disables actions. It does not queue them. A queued roll that arrives two minutes
  late is worse than one the player has to enter again.
- **A change made by the Keeper is noticeable.** When hit points drop, the number should show
  that it moved, with the amount, for a few seconds. On paper the player writes it themselves and
  so cannot miss it. On a phone they can.
- **The screen should stay awake during play** if the browser allows it. Browsers have a wake
  lock feature for this. MDN's compatibility data, read on 2026-12-24, lists it in Chrome from
  version 84, including on Android, in Firefox from 126, and in Safari on the iPhone from 16.4.
  On the iPhone it did not work for a page added to the Home Screen until 18.4. The feature
  needs a secure address, so it does nothing over plain HTTP on home Wi-Fi. I have not tried it
  on a phone.

The Keeper's screen is the same data for every investigator at once: one row per investigator
with the four numbers and the conditions, and the commands from §4 one tap away.

---

## 9. Behaviours to test

**Pure**, with no database: the damage rules in §5 are a function from maximum HP, current HP,
current conditions and an amount, to new HP and a list of conditions.

- A blow equal to the maximum kills.
- A blow of exactly half an even maximum is a major wound. For a maximum of 11, a blow of 5 is
  not and a blow of 6 is.
- Two small blows never cause a major wound.
- HP never goes below 0.
- Reaching 0 without a major wound gives `unconscious` and not `dying`.
- Reaching 0 with a major wound, whether from this blow or an earlier one, gives `dying`.
- A second blow of major-wound size starts no second `major_wound` and still gives `prone`.
- A blow the size of the maximum kills an investigator who is already at 0.
- Healing never exceeds the maximum.
- A Luck award never exceeds 99.

**With a database**

- Attaching an investigator creates its state from the frozen sheet. Attaching it a second time
  does not reset it.
- A player cannot apply damage, heal, award Luck or correct a number.
- A player can spend their own magic points and cannot spend another player's.
- A spend larger than current magic points is refused and nothing changes.
- Every command appends exactly one event and raises `version` by one.
- Two damage commands sent at the same moment both land, and the final HP reflects both.
- Voiding the latest damage entry restores hit points and the conditions exactly.
- Voiding a damage entry is refused when a later entry also changed hit points.
- Voiding a damage entry is allowed when the only later events are rolls and Luck spends.
- The void route refuses a Luck spend and a Sanity loss, which are undone elsewhere.
- Another player's read has `null` for `sheet` and `state`.
- Another player gets 403 for an investigator's history, and any player gets 403 for the
  campaign's history.
- `state.changed` reaches the owner and the Keeper and no other player.

---

## 10. Order of work

1. The migration, and state creation when an investigator is attached.
2. The read route, with the filter for other players. The phone can now show a live sheet that
   never changes.
3. The pure damage function and its tests.
4. The damage and healing commands, with the event log.
5. `state.changed` on the stream. The first moment a Keeper's action shows up on a player's
   phone.
6. Magic points, Luck awards, conditions by hand, and corrections.
7. Void.
8. The two history routes.

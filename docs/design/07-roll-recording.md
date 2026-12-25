# Percentile Roll Recording — Design Spec (draft)

**Status:** draft for review, 2026-12-24. Nothing here is built. This is feature 4 in
`02-feature-roadmap.md`. It needs `06-live-sheet-and-play-state.md` first.

Players roll real dice. The app's job is to take the number, work out what it means against the
investigator's rating, show the room, and remember it. The sanity tracker, skill improvement and
the chase tracker are all built on the roll this spec defines.

The mechanics are in `11-dice-and-skill-rolls.md` and are not repeated here. This spec says which
parts of them the first version builds, and what shape they take.

---

## 1. Goals and limits

**In the first version**

- A roll of a skill, a characteristic, or Luck, at regular, hard or extreme difficulty.
- The number typed in by the player, or rolled by the server on request.
- The success level worked out by the server, including critical and fumble.
- Bonus and penalty dice recorded on the roll.
- The Keeper asking one investigator or several for a roll.
- Spending Luck on a roll, and pushing a failed roll.
- The Keeper voiding a roll.

**Left out**

- Opposed rolls and combined rolls (`11-dice-and-skill-rolls.md` §7 and §8). Open question 6,
  on how an opposed roll is settled, stays open.
- The group Luck roll, where the unluckiest investigator rolls for everyone.
- Hidden difficulty, and rolls the Keeper makes in secret.
- Rolls for non-player characters. There are none in the app yet.
- Damage rolls. The Keeper enters damage as a number (`06-live-sheet-and-play-state.md` §5).
- The request, roll, change, freeze lifecycle in `30-authority-visibility-and-event-log.md` §2.

---

## 2. The classification function

One pure function turns a number into a result. It is the heart of this feature and it needs no
database, so it belongs beside `dice.rs` and can be tested exhaustively.

**Inputs:** the rating, the difficulty, the natural roll (what the dice showed), the Luck spent,
and the fumble policy.

**Outputs:** the three targets, the fumble threshold, the level, and whether the roll met the
difficulty.

The steps are the pipeline in `11-dice-and-skill-rolls.md` §11, with one addition for Luck from
`16-luck-magic-mp.md` §3.3:

1. The targets are the rating, half the rating, and a fifth of the rating, each rounded down.
2. The fumble threshold is 96 when the chance is under 50, and 100 otherwise. Which "chance" is
   meant is open question 1. The function takes it as a policy value so the answer is one switch.
3. **Critical and fumble are read from the natural roll.** A natural 01 is a critical. A natural
   roll at or past the fumble threshold is a fumble. Luck cannot create the first or remove the
   second.
4. Otherwise the level is read from the **effective roll**, which is the natural roll minus the
   Luck spent: extreme, hard, regular or failure. A target of 0 cannot be met.
5. The roll succeeded if its level is at least the difficulty. A critical meets any difficulty,
   including one whose target has fallen to 0. That is the answer this spec gives to open
   question 2.

The levels have a fixed order: fumble, failure, regular, hard, extreme, critical.

**Where the research docs disagree.** `11-dice-and-skill-rolls.md` §12 says a Luck spend that
would land exactly on 01 is rejected. `16-luck-magic-mp.md` §3.3 says it is allowed and counts as
an extreme success. Step 4 above follows the second, because it needs no special case: the
effective roll only ever sets the level between failure and extreme. This is open question 147.

**Store what was decided, not how to decide it again.** The targets, the fumble threshold, the
level and the success flag are saved on the roll. A later change to the skill value or to the
fumble policy must not re-grade a roll that has already happened.

---

## 3. Data

```sql
-- Per-campaign rule choices. See section 10.
ALTER TABLE campaigns ADD COLUMN rules JSONB NOT NULL DEFAULT '{}';

CREATE TABLE roll_requests (
    id           UUID PRIMARY KEY,
    campaign_id  UUID        NOT NULL REFERENCES campaigns (id),
    requested_by UUID        NOT NULL REFERENCES users (id),
    subject_kind TEXT        NOT NULL,
    subject_id   TEXT,
    difficulty   TEXT        NOT NULL,
    bonus_dice   INTEGER     NOT NULL DEFAULT 0,
    penalty_dice INTEGER     NOT NULL DEFAULT 0,
    -- Copied to every roll that answers the request.
    allow_luck   BOOLEAN     NOT NULL DEFAULT TRUE,
    allow_push   BOOLEAN     NOT NULL DEFAULT TRUE,
    note         TEXT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    closed_at    TIMESTAMPTZ
);

CREATE TABLE rolls (
    id            UUID PRIMARY KEY,
    campaign_id   UUID        NOT NULL REFERENCES campaigns (id),
    character_id  UUID        NOT NULL REFERENCES characters (id),

    -- What was rolled.
    subject_kind  TEXT        NOT NULL,   -- 'skill' | 'characteristic' | 'luck' | 'sanity'
    subject_id    TEXT,                   -- a skill id or a characteristic key; NULL for luck and sanity
    subject_name  TEXT        NOT NULL,   -- as shown at the time
    rating        INTEGER     NOT NULL,   -- the value rolled against, at the time
    difficulty    TEXT        NOT NULL,   -- 'regular' | 'hard' | 'extreme'
    bonus_dice    INTEGER     NOT NULL DEFAULT 0,
    penalty_dice  INTEGER     NOT NULL DEFAULT 0,

    -- The dice.
    dice_source   TEXT        NOT NULL,   -- 'declared' | 'server'
    declared_by   UUID        REFERENCES users (id),
    natural_roll  INTEGER     NOT NULL,
    candidates    JSONB,                  -- every tens-die reading of a server roll; NULL when declared
    luck_spent    INTEGER     NOT NULL DEFAULT 0,
    -- Later features turn these off for particular rolls: a chase roll cannot be pushed, and
    -- the INT roll after a Sanity loss allows neither.
    allow_luck    BOOLEAN     NOT NULL DEFAULT TRUE,
    allow_push    BOOLEAN     NOT NULL DEFAULT TRUE,

    -- The verdict, frozen at the time.
    target_regular INTEGER    NOT NULL,
    target_hard    INTEGER    NOT NULL,
    target_extreme INTEGER    NOT NULL,
    fumble_min     INTEGER    NOT NULL,
    level          TEXT       NOT NULL,   -- 'fumble' | 'failure' | 'regular' | 'hard' | 'extreme' | 'critical'
    succeeded      BOOLEAN    NOT NULL,

    -- Links.
    request_id    UUID        REFERENCES roll_requests (id),   -- the Keeper's request this answers
    pushed_from   UUID        REFERENCES rolls (id),   -- set on a pushed roll
    note          TEXT,
    voided_at     TIMESTAMPTZ,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT rolls_natural_range CHECK (natural_roll BETWEEN 1 AND 100),
    CONSTRAINT rolls_luck_range    CHECK (luck_spent >= 0 AND luck_spent < natural_roll)
);

-- A roll can be pushed once.
CREATE UNIQUE INDEX rolls_one_push ON rolls (pushed_from) WHERE pushed_from IS NOT NULL;

CREATE INDEX rolls_character_idx ON rolls (character_id, created_at DESC);

CREATE TABLE roll_request_targets (
    request_id   UUID NOT NULL REFERENCES roll_requests (id) ON DELETE CASCADE,
    character_id UUID NOT NULL REFERENCES characters (id),
    roll_id      UUID REFERENCES rolls (id),          -- filled in when the player answers
    PRIMARY KEY (request_id, character_id)
);
```

`sanity` is listed as a subject kind so that `08-sanity-tracker.md` can store its rolls in the
same table.

Every recorded roll also appends a row to `play_events`, so the investigator's history
(`06-live-sheet-and-play-state.md` §7) shows rolls and damage in one list.

**Where the rating comes from**

| Subject | Rating |
|---|---|
| A skill | The frozen sheet's value, plus growth once `09-skill-improvement.md` exists. |
| Cthulhu Mythos | The sum of its growth rows, and 0 when there are none. It is on no frozen sheet (`09-skill-improvement.md` §3.4). |
| A characteristic | The frozen sheet's value. |
| Luck | The **current** Luck in the play state, not the starting Luck. |

The server looks the rating up. A client never sends it.

**Credit Rating is not in the skill list.** `projection.rs` leaves it out of `sheet.skills` and
gives it its own block, `sheet.creditRating`. A lookup by skill id has to check there for the
pack's Credit Rating skill. Every other skill in the pack is in `sheet.skills`, including the
ones the investigator put no points into.

A roll of a skill id that is not in `sheet.skills`, is not the Credit Rating skill, and is not
the reserved id `cthulhu-mythos` is refused.

---

## 4. Recording a roll

`POST /campaigns/:id/investigators/:characterId/rolls`

```jsonc
{
  "subject": { "kind": "skill", "id": "spot-hidden" },
  "difficulty": "hard",
  "bonusDice": 0,
  "penaltyDice": 0,
  "source": "declared",       // or "server"
  "naturalRoll": 23,          // required when declared, forbidden when server
  "requestId": null,          // set when answering a Keeper's request
  "note": "searching the office"
}
```

The owner may record a roll for their own investigator. The Keeper may record one for anyone,
which covers a player whose phone has died. `declared_by` says who typed it.

**Declared dice.** The number must be a whole number from 1 to 100. Nothing else can be checked,
and nothing else should be: at this table the dice are on the table.

**Bonus and penalty dice with real dice.** The player rolls the extra tens die, picks the right
result, and types the final number. The counts are recorded and nothing more. They matter later
for the improvement mark (open question 13). A bonus die and a penalty die cancel, so the server
stores the net: after cancelling, at most one of `bonus_dice` and `penalty_dice` is above zero,
and neither is above two.

**Server dice.** `dice.rs` has `roll_d100`, which is enough for a plain roll. With a bonus or
penalty die it is not: the units die is rolled once and shared, and each extra die is another
tens die (`11-dice-and-skill-rolls.md` §5). Rolling two full d100s and keeping one gives the
wrong odds. A new function has to build every candidate and keep the lowest or the highest, and
the candidates are saved so the phone can show the dice.

**The response** is the roll and what can be done with it next.

```jsonc
{
  "roll": { "id": "…", "level": "regular", "succeeded": false, "naturalRoll": 23,
            "rating": 40, "targets": { "regular": 40, "hard": 20, "extreme": 8 }, "…": "…" },
  "options": {
    "luck": [
      { "reach": "hard",    "cost": 3  },
      { "reach": "extreme", "cost": 15 }
    ],
    "canPush": true
  }
}
```

**The server works out the options.** The phone shows buttons for exactly what `options` lists.
`options.luck` holds a level only when the investigator has enough Luck to reach it and §5
allows the spend. The phone never decides for itself whether Luck can be spent or a roll can be
pushed. The rules for both have enough exceptions that two implementations would drift apart.

---

## 5. Spending Luck

`POST /campaigns/:id/rolls/:rollId/luck` with `{ "amount": 3 }`. Owner only.

Spending Luck is an optional rule, so it is a campaign setting, on by default.

**Allowed when all of these hold** (`16-luck-magic-mp.md` §3.2 and §3.3):

- The setting is on.
- The roll has `allow_luck` set.
- The roll is of a skill or a characteristic. Not Luck, not Sanity.
- The roll is not a pushed roll, and has not been pushed.
- The roll is not voided.
- The natural roll is not a fumble.
- The roll is the investigator's most recent one that has not been voided.
- The amount is at least 1, at most the investigator's current Luck, and leaves the effective
  roll at 1 or more.

"Most recent" is the stand-in for a freeze step. It stops a player from reaching back three rolls
to rescue one after seeing how the scene went, without the app needing to know when a scene ends.

**Effect, in one transaction:** current Luck goes down by the amount, `luck_spent` on the roll
goes up by it, and the level and success flag are worked out again with the same stored targets.
An event of kind `luck.spent` is appended, pointing at the roll.

**Lock order.** A Luck spend touches two rows, the play state and the roll. So does voiding a
roll. Both must lock the play state first and the roll second. If one took them in the other
order, two requests arriving together could each wait on the other for ever.

A player may spend twice on the same roll, for example first to reach a success and then, on
second thoughts, to reach a hard success. The amounts add up.

Spent Luck does not come back if the player regrets it. The Keeper can void the roll (§8).

The rules in this section are this spec's answers to open question 8.

---

## 6. Pushing a roll

`POST /campaigns/:id/rolls/:rollId/push` with the same dice fields as §4. Owner or Keeper.

**Allowed when all of these hold** (`11-dice-and-skill-rolls.md` §6):

- The original roll did not succeed.
- It has `allow_push` set.
- It is of a skill or a characteristic.
- It is not a fumble. Pushing a fumble is a house rule and is left out.
- It is not itself a pushed roll, and has not already been pushed.
- No Luck was spent on it.
- It is not voided.

A push creates a **new roll** with `pushed_from` pointing at the original. It uses the same
subject and difficulty. The original stays in the record as the failure it was.

Luck cannot be spent on the pushed roll.

**A failed push** is where the Keeper brings in a serious consequence. The app does not choose
one. It marks the result as a failed push on the Keeper's screen so that it is not missed.

The rules also treat some second attempts as pushes even when nobody says the word, such as
another investigator trying the same lock. The app cannot see that. It is open question 3, and
for now it is the Keeper's call at the table.

---

## 7. Keeper requests

`POST /campaigns/:id/roll-requests`

```jsonc
{
  "subject": { "kind": "skill", "id": "listen" },
  "difficulty": "regular",
  "bonusDice": 0,
  "penaltyDice": 0,
  "characterIds": ["…", "…"],     // or "all" for every attached investigator
  "allowPush": true,              // optional; false for a roll that cannot be pushed
  "allowLuck": true,              // optional
  "note": "something moves upstairs"
}
```

Each targeted player's phone shows a prompt: the skill, the difficulty, and a box for the
number. When the player answers, the roll is recorded with the request's settings, and the
Keeper's screen fills in one result at a time.

- A player can answer a request once. The answer can then be pushed or have Luck spent on it
  like any other roll.
- The request fixes the subject, the difficulty and the dice. An answer that tries to change
  them is refused.
- The request can switch pushing or Luck off for its rolls. The rules do not allow pushing an
  attack roll in a fight (`11-dice-and-skill-rolls.md` §12), and the app cannot tell a fight
  from any other tense moment. This switch is how the Keeper says so. A roll a player makes
  unasked has both switched on.
- The Keeper closes a request when the table has moved on. An unanswered prompt then disappears
  from the phone.
- Nothing times out. People get up to make tea.

`POST /campaigns/:id/roll-requests/:requestId/close` closes a request. Keeper only.

**What is waiting on me.** A phone that reconnects has missed the messages that would have
raised its prompts. So one read returns everything the caller still owes the table:
`GET /campaigns/:id/pending`. In this spec that is the open requests their investigator has not
answered. Later specs add their own kinds to the same list: an unfinished Sanity check, the
steps of an open improvement phase, and a chase that is running. The Keeper's version lists what
each player still owes. The phone calls it together with the room snapshot after every
reconnect (`05-campaign-room.md` §8.2).

Players can also roll without being asked, by tapping a skill. They choose the difficulty the
Keeper told them out loud. Regular is the default.

---

## 8. Voiding a roll

`POST /campaigns/:id/rolls/:rollId/void`. Keeper only.

A voided roll stays in the record, marked. It no longer counts for anything.

- Luck spent on it is given back, as a new `luck.refunded` event. It is a fresh change, not a
  rewind, so it does not depend on what happened since. It stops at 99.
- If it answered a request, the player can answer again.
- If it was pushed, the pushed roll is voided with it.
- An improvement mark that came from it is withdrawn (`09-skill-improvement.md`).

**Two kinds of roll are different.** A Sanity roll, or the INT roll of a Sanity check, is not
voided here. It is undone by voiding the investigator's result in that check
(`08-sanity-tracker.md` §6). A chase roll can be voided here, but voiding it after it was
resolved moves nobody back. The Keeper corrects the chase by hand (`10-chase-tracker.md` §5).

---

## 9. Who sees a roll

| Data | Keeper | The roller | Other players |
|---|---|---|---|
| That a roll happened, what was rolled, the level, whether it succeeded | yes | yes | yes |
| The number, the rating, the targets, Luck spent | yes | yes | no |

At a table everyone sees the dice land, so the outcome is public. The exact rating stays with
the sheet's owner, in line with `05-campaign-room.md` §5.

The code that records a roll should take "is this public" as an argument. Skill, characteristic
and Luck rolls are. The rolls inside a Sanity check are not (`08-sanity-tracker.md` §7).

**Live messages**

| Type | Audience | Data |
|---|---|---|
| `roll.requested` | each targeted player, and the Keeper | The request. |
| `roll.request.closed` | each targeted player, and the Keeper | `requestId`. |
| `roll.recorded` | the roller and the Keeper | The full roll and its options. |
| `roll.public` | everyone | Investigator, subject, level, succeeded, and whether it was a push. |
| `roll.changed` | as for the two above | Sent after a Luck spend or a void, in full and in public form. |

---

## 10. Campaign settings

This is the first feature that needs per-campaign rule choices. A `rules` JSON column on
`campaigns` holds them, with defaults filled in by the server when a key is missing.

| Setting | Default | Open question |
|---|---|---|
| `luckSpend` | on | 8 |
| `fumbleBasis` | `difficulty` (the chance after difficulty is applied) | 1 |

`PATCH /campaigns/:id` from `05-campaign-room.md` §6 takes a `rules` object as well as a name,
and the room snapshot gains a `rules` field so the Keeper's settings screen can show them.

Only the Keeper changes settings. A change affects rolls made after it. Rolls already recorded
keep the fumble threshold they were given.

---

## 11. Behaviours to test

**The classification function**, taken from `11-dice-and-skill-rolls.md` §12:

- 01 is a critical at rating 1, and still succeeds when the difficulty is extreme.
- 100 is a fumble at every rating, including ratings over 100.
- 96 to 99 are failures at rating 50 and fumbles at rating 49.
- Rating 4 at extreme difficulty: the extreme target is 0, so only 01 succeeds.
- A regular success against extreme difficulty has the level `regular` and did not succeed.
- A rating of 110 has a hard target of 55 and an extreme target of 22.
- With `fumbleBasis` set to `difficulty`, a rating of 60 at hard difficulty fumbles on 96. With
  it set to `base`, the same roll fumbles only on 100.
- Natural 68 against rating 60 with 8 Luck spent is a regular success.
- A natural fumble stays a fumble whatever Luck is spent.
- Luck spent down to an effective roll of 1 is an extreme success, not a critical.

**Server dice**

- A plain roll is always from 1 to 100.
- With one bonus die, a units die of 0 and tens dice of 00 and 40, the candidates are 100 and 40
  and the result is 40.
- With one penalty die and the same dice, the result is 100.
- Equal bonus and penalty dice roll a single tens die.

**Recording**

- A declared roll of 0 or 101 is refused.
- A player cannot record a roll for another player's investigator. The Keeper can.
- A Luck roll is made against current Luck, not starting Luck.
- The rating in the request body, if a client sends one, is ignored or refused.
- A Cthulhu Mythos roll with no awards yet is made against 0. A roll of an unknown skill id is
  refused.
- A Credit Rating roll is made against `sheet.creditRating.value` plus growth.

**Luck**

- A spend larger than current Luck is refused and nothing changes.
- A spend on a Luck roll, a Sanity roll, a pushed roll, a fumble, or any roll but the most recent
  is refused.
- A spend lowers current Luck and updates the roll in the same transaction.
- Nobody but the owner can spend Luck on a roll. The Keeper cannot, and another player cannot.
- With the setting off, every spend is refused and `options.luck` is empty.
- `options.luck` leaves out a level that costs more Luck than the investigator has.

**Push**

- A successful roll cannot be pushed. A Luck roll and a Sanity roll cannot be pushed.
- A roll with Luck spent on it cannot be pushed.
- A roll cannot be pushed twice. Two push requests sent at the same moment produce one pushed
  roll.
- Luck cannot be spent on a pushed roll.

**Requests and voiding**

- A request reaches only the targeted players and the Keeper.
- A roll that answers a request with pushing switched off cannot be pushed.
- A player cannot answer the same request twice.
- The pending list holds an unanswered request and drops it once it is answered or closed.
- Voiding a roll gives back the Luck spent on it.
- Voiding a roll that was pushed voids the pushed roll too.
- Other players receive the level of a roll and never its number or rating.

---

## 12. Order of work

1. The classification function and its tests. No database, no HTTP.
2. The `rolls` table and recording a declared roll at regular difficulty. Publish `roll.recorded`
   and `roll.public`. This is the smallest slice from the roadmap, and the first time the app
   does something at the table that paper cannot.
3. Difficulty, and bonus and penalty dice as recorded counts.
4. Server dice, including the shared units die.
5. Luck rolls.
6. Keeper requests, closing one, and the pending list.
7. Luck spending, with the `options` in the response and the campaign setting.
8. Pushing.
9. Voiding.

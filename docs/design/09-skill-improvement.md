# Skill Improvement — Design Spec (draft)

**Status:** draft for review, 2026-12-24. Nothing here is built. This is feature 6 in
`02-feature-roadmap.md`. It needs `07-roll-recording.md` first.

On paper, a player ticks the box beside a skill when a roll with it succeeds. Between scenarios
they roll for each ticked skill to see whether it improves. This spec moves both halves into the
app: the tick becomes a **mark** the server sets, and the between-scenario rolls become an
**improvement phase** the Keeper starts.

The mechanics are in `12-skills-and-improvement.md` §5 and §6.

---

## 1. Goals and limits

**In the first version**

- A mark set automatically by a successful skill roll, and withdrawn if that roll stops counting.
- The Keeper setting or clearing a mark by hand.
- An improvement phase: one improvement roll per marked skill, a gain when it succeeds, and the
  mark cleared either way.
- The Sanity reward for bringing a skill to 90 or more.
- Keeper awards to a skill, which is how Cthulhu Mythos and Credit Rating move.
- The optional Luck recovery roll during the phase.

**Left out**

- Training and study between scenarios (`12-skills-and-improvement.md` §10).
- Characteristic changes after creation, including EDU.
- Credit Rating's effect on cash and assets when it changes.

---

## 2. Growth: where improved values live

The frozen sheet never changes. Gains are rows in a ledger, and a skill's live value is the
frozen value plus the sum of its ledger rows. The half and fifth are worked out from that total.

```sql
CREATE TABLE skill_growth (
    id           BIGSERIAL PRIMARY KEY,
    character_id UUID        NOT NULL REFERENCES characters (id),
    skill_id     TEXT        NOT NULL,
    amount       INTEGER     NOT NULL,       -- can be negative for a Keeper award
    reason       TEXT        NOT NULL,       -- 'improvement' | 'keeper_award'
    event_id     BIGINT      NOT NULL REFERENCES play_events (id),
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX skill_growth_character_idx ON skill_growth (character_id, skill_id);
```

This is the "Growth" layer named in `06-live-sheet-and-play-state.md` §1. It is the same idea as
the adjustments ledger in `90-backend-implications.md` §A.2, with one column where that design
has five.

**A ceiling.** The rules give no hard limit, and a skill at 99 can still improve
(`12-skills-and-improvement.md` §12). That doc recommends a configurable maximum with a default
of 99. This version follows it as a campaign setting. Open question 16.

---

## 3. Marks

```sql
CREATE TABLE skill_marks (
    character_id   UUID   NOT NULL REFERENCES characters (id),
    skill_id       TEXT   NOT NULL,
    -- The roll that earned it. NULL when the Keeper set it by hand.
    source_roll_id UUID   REFERENCES rolls (id),
    set_by_event   BIGINT NOT NULL REFERENCES play_events (id),
    PRIMARY KEY (character_id, skill_id)
);
```

**A mark is there or it is not.** The primary key makes a second mark on the same skill
impossible. Ten successes with one skill earn one improvement roll, not ten. The rules doc calls
this the most important detail to get right.

### 3.1 When a roll earns a mark

One pure function decides. A roll earns a mark when all of these hold:

- It is a skill roll. Characteristic, Luck and Sanity rolls never mark anything.
- It succeeded against its difficulty. A regular success on a hard task did not.
- It would have succeeded without Luck. A roll that Luck turned from a failure into a success
  earns nothing. A roll that already succeeded and had Luck spent to improve its level still
  earns the mark (open question 75).
- It was made with no net bonus die, if the campaign setting says a bonus die forfeits the mark.
  That setting is on by default, following the rules doc, and is open question 13. A penalty die
  never forfeits it.
- The skill can be improved by experience. Cthulhu Mythos and Credit Rating cannot.
- The roll is not voided.

A successful **pushed** roll earns the mark.

### 3.2 When the answer can change

`07-roll-recording.md` has no freeze step, so a roll can change after it is recorded. Two things
can happen to it.

- **Luck is spent on it.** Under §3.1 this never changes the answer. A roll that earned a mark
  succeeded without Luck, and spending Luck afterwards only improves its level. A roll that
  failed without Luck earns nothing however much is spent. So the test in §3.1 looks at the
  natural roll and the mark is safe to set at once. If open question 75 is answered the other
  way, so that any Luck spend forfeits the mark, a spend becomes a second reason to withdraw.
- **The roll is voided.** If the mark's `source_roll_id` is this roll, the mark is withdrawn.

**Withdrawing must not rob the player.** Suppose roll A earns the mark, roll B with the same
skill also succeeds later, and then the Keeper voids A. The mark should stay, because B earned
it too. So on withdrawal the server looks for another roll of that skill, since the last
improvement phase, that passes §3.1. If there is one, the mark's `source_roll_id` moves to it.
If there is none, the mark is deleted.

This answers open question 20 for the case this version can reach.

### 3.3 By hand

The Keeper can set a mark on any improvable skill and clear any mark. A mark set by hand has no
source roll, and voiding rolls never removes it. Its `set_by_event` is a `mark.set` event. A
mark earned by a roll points at the event that recorded the roll.

### 3.4 Cthulhu Mythos, and why the content pack does not change

Two skills can never be improved by experience: Credit Rating and Cthulhu Mythos.

**Credit Rating needs nothing new.** `content::Skill` already has a `credit_rating` flag, and the
mark test can read it.

**Cthulhu Mythos is not in the starter pack and has to stay out of it.**
`01-signup-wizard-spec.md` §5 says it is never offerable at creation. The test
`spec5_cthulhu_mythos_is_never_offerable_at_creation` in
`backend/tests/spec_suite/roster_and_lifecycle.rs` fails if any skill in the creation catalogue
has "mythos" or "cthulhu" in its id. An earlier draft of this section added the skill to the
pack. That would have broken the test and gone against a decision already made.

So Cthulhu Mythos exists in play only.

- It has a reserved skill id, `cthulhu-mythos`. The play code knows it. The creation catalogue
  and every frozen sheet do not contain it.
- Its value is the sum of its `skill_growth` rows. No rows means 0.
- It rises only through a Keeper award (§5). It is never marked and never has an improvement
  step.
- It can be rolled like any skill. A roll of it earns no mark.
- Maximum Sanity is 99 minus its value, everywhere that maximum is used.

Until a Keeper makes the first award, its value is 0 and maximum Sanity is 99 for everyone, with
no special case in the code.

A lookup of any other skill id that is not on the frozen sheet is refused. This one id is the
exception.

This needs no migration, no change to `starter_pack.json`, and no change to any existing test.
Whether a play-only skill is the right home for it is open question 150.

---

## 4. The improvement phase

```sql
CREATE TABLE improvement_phases (
    id          UUID PRIMARY KEY,
    campaign_id UUID        NOT NULL REFERENCES campaigns (id),
    started_by  UUID        NOT NULL REFERENCES users (id),
    started_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    closed_at   TIMESTAMPTZ
);

-- One phase open per campaign at a time.
CREATE UNIQUE INDEX improvement_phases_one_open ON improvement_phases (campaign_id)
    WHERE closed_at IS NULL;

CREATE TABLE improvement_steps (
    phase_id     UUID    NOT NULL REFERENCES improvement_phases (id) ON DELETE CASCADE,
    character_id UUID    NOT NULL REFERENCES characters (id),
    skill_id     TEXT    NOT NULL,
    value_before INTEGER NOT NULL,        -- the skill's value when the phase started
    -- 'awaiting_roll' | 'awaiting_gain' | 'awaiting_reward' | 'done'
    step         TEXT    NOT NULL,
    roll         INTEGER,                 -- the d100
    improved     BOOLEAN,
    gain         INTEGER,                 -- 1 to 10
    sanity_reward INTEGER,                -- 2 to 12, only on reaching 90
    PRIMARY KEY (phase_id, character_id, skill_id)
);
```

### 4.1 The flow

1. **The Keeper starts the phase** and chooses which investigators take part. The default is
   everyone attached. For each of them, the server creates one step per marked skill.
2. **Each player works through their steps** on their phone, in any order.
   - They roll d100 and type it, or ask the server to roll.
   - The skill improves if the roll is **higher than the skill's value**, or at or above the
     always-improve number. That number is 95 in the rules doc and may be 96: open question 12.
     It is one campaign setting.
   - If it improved, they roll a d10 for the gain. A row is added to `skill_growth`.
   - If the gain took the skill from below 90 to 90 or more, they roll 2D6 and gain that much
     Sanity, up to the maximum.
   - The mark is deleted, whether or not the skill improved.
3. **The Keeper closes the phase.** A step nobody rolled is dropped and **its mark stays**, so a
   player who missed the session rolls next time.

The improvement roll is not a skill roll. It is not stored in the `rolls` table, earns no mark,
and Luck cannot be spent on it (`16-luck-magic-mp.md` §3.2).

**The roll is against the skill's own value**, the frozen value plus growth, with no temporary
changes. Open question 14.

### 4.2 Why it cannot run twice

The primary key on `improvement_steps` allows one step per skill per phase. A step moves forward
only: a request to roll a step that is already past `awaiting_roll` is refused. So a double tap,
a retry after a dropped connection, or two phones signed in to the same account cannot improve a
skill twice. `12-skills-and-improvement.md` §6 names this as a requirement.

### 4.3 The Sanity reward fires once

The test is a strict crossing: below 90 before the gain, 90 or more after. A skill that started
at 90 never earns it, and a skill that crossed last time does not earn it again.

One more condition makes that true in every case. A Keeper award can be negative, so a skill
could cross 90, be lowered, and cross again. The rules give the reward once per skill, ever. So
the reward is skipped when an earlier step for the same investigator and skill already carries
one. The `improvement_steps` rows are the record, and no new column is needed.

### 4.4 Who takes part

Open question 21 asks whether the phase is for the whole party or one investigator at a time.
This design is both: the phase belongs to the campaign, the steps belong to investigators, and
anything left undone keeps its mark.

### 4.5 Luck recovery

An optional rule lets each investigator roll d100 during the phase and gain 1D10 Luck if the
roll is above their current Luck (`16-luck-magic-mp.md` §4.1). It is the same shape as a skill
step, so it is stored as a step under the reserved skill id `luck`, behind a campaign setting
that is off by default. The gain goes to current Luck in the play state, not to `skill_growth`,
and stops at 99.

---

## 5. Keeper awards

`POST …/investigators/:characterId/skills/:skillId/award` with `amount` and `reason`.

This adds a `skill_growth` row with the reason `keeper_award`. It is how Cthulhu Mythos rises and
how Credit Rating moves, since neither is ever marked. The amount can be negative.

**Limits.** An award never takes a skill below 0. It never takes one above `maxSkillValue`. It
never takes Credit Rating or Cthulhu Mythos above 99, whatever that setting says
(`12-skills-and-improvement.md` §12). An award that would cross a limit is cut down to fit, and
the `skill_growth` row records the amount that was applied.

**A Cthulhu Mythos award lowers maximum Sanity.** In the same transaction, if current Sanity is
now above the new maximum, it is pulled down to it. That is not a Sanity loss and triggers
nothing (`08-sanity-tracker.md` §6).

---

## 6. Endpoints

| Method and path | Who | What it does |
|---|---|---|
| `POST …/investigators/:characterId/marks` | Keeper | Body `skillId`. Sets a mark by hand. |
| `DELETE …/investigators/:characterId/marks/:skillId` | Keeper | Clears a mark. |
| `POST /campaigns/:id/improvement-phases` | Keeper | Body `characterIds` or `"all"`. Starts a phase and creates the steps. |
| `GET /campaigns/:id/improvement-phases/:phaseId` | member | The Keeper sees every step. A player sees their own. |
| `POST …/improvement-phases/:phaseId/steps/:characterId/:skillId/roll` | owner or Keeper | The d100. |
| `POST …/improvement-phases/:phaseId/steps/:characterId/:skillId/gain` | owner or Keeper | The d10. |
| `POST …/improvement-phases/:phaseId/steps/:characterId/:skillId/reward` | owner or Keeper | The 2D6. |
| `POST …/improvement-phases/:phaseId/close` | Keeper | Ends the phase. |
| `POST …/investigators/:characterId/skills/:skillId/award` | Keeper | §5. |

Dice fields follow `07-roll-recording.md` §4: `source`, and a value when the dice are declared.

**On the live sheet.** The read in `06-live-sheet-and-play-state.md` §7 gains a `skills` list
beside `sheet`: each skill's id, its live value with half and fifth, and whether it is marked.
`sheet` stays the frozen sheet, so a phone can show what the investigator started with and what
they have now. Live values and marks go to the owner and the Keeper only.

**Campaign settings added:** `bonusDieForfeitsMark` (on), `alwaysImproveFrom` (95),
`maxSkillValue` (99), `luckRecovery` (off).

**Live messages:** `improvement.started` to the owner of each investigator taking part and to
the Keeper, `improvement.step` to the step's owner and the Keeper after each roll, and
`improvement.closed` to the same people. `mark.changed` goes to the owner and the Keeper when a
mark is set or cleared. Steps that are not `done` appear in their owner's pending list
(`07-roll-recording.md` §7).

---

## 7. Behaviours to test

**The mark function**

- A successful skill roll earns a mark. A failed one does not.
- A regular success against hard difficulty earns nothing.
- A characteristic, Luck or Sanity roll earns nothing.
- A roll that failed naturally and succeeded with Luck earns nothing.
- A roll that succeeded naturally and had Luck spent to reach a better level earns the mark.
- A successful pushed roll earns the mark.
- With the setting on, a roll with a net bonus die earns nothing. A roll with a penalty die does.
- A Credit Rating roll earns nothing. A Cthulhu Mythos roll earns nothing.

**Marks**

- Ten successes with one skill leave one mark.
- A failed roll, then Luck spent on it to succeed, leaves no mark.
- A successful roll, then Luck spent on it to reach a better level, keeps its mark.
- Voiding the only roll that earned a mark removes the mark.
- Voiding one of two rolls that earned a mark leaves the mark, now pointing at the other.
- Voiding a roll never removes a mark the Keeper set by hand.
- A player cannot set or clear a mark.

**The phase**

- Starting a phase creates one step per marked skill and none for unmarked skills.
- A second phase cannot start while one is open.
- A roll above the skill's value improves it. A roll equal to the value does not.
- A roll of 95 improves a skill at 99 when `alwaysImproveFrom` is 95.
- A gain of 0 or 11 is refused.
- The mark is gone after the step, whether or not the skill improved.
- A skill going from 86 to 91 earns the Sanity reward. One going from 91 to 95 does not.
- A skill that earned the reward, was lowered below 90 by an award, and crosses 90 again earns
  no second reward.
- An award that would take Credit Rating above 99 is cut down to reach 99 exactly.
- The Sanity reward never lifts Sanity above the maximum.
- Rolling the same step twice is refused, and the skill improves once.
- Closing a phase leaves the marks of every step that was not rolled.
- A skill never rises above `maxSkillValue`.

**Awards**

- A Cthulhu Mythos award that lowers maximum Sanity below current Sanity pulls current Sanity
  down, and the day's Sanity loss does not change.
- The first Cthulhu Mythos award of 5 gives the skill a value of 5 and a maximum Sanity of 94.
- An award to a skill id that is neither on the frozen sheet, nor Credit Rating, nor
  `cthulhu-mythos` is refused.
- The Keeper cannot set a mark on Cthulhu Mythos or Credit Rating.

---

## 8. Order of work

1. The `skill_growth` ledger and live skill values on the sheet, with Keeper awards as the only
   way to add a row. This proves the growth layer before anything depends on it.
2. The mark function and its tests.
3. Marks set when a roll is recorded, and shown on the sheet.
4. Marks set and cleared by hand.
5. Withdrawal when a roll is voided.
6. The improvement phase for one investigator: roll and gain.
7. The Sanity reward.
8. Closing a phase, and phases for several investigators.
9. Cthulhu Mythos as a play-only skill (§3.4), and Luck recovery.

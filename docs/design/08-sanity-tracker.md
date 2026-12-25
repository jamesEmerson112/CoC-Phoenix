# Sanity Tracker — Design Spec (draft)

**Status:** draft for review, 2026-12-24. Nothing here is built. This is feature 5 in
`02-feature-roadmap.md`. It needs `07-roll-recording.md` first.

The Keeper calls a Sanity check. Each affected player rolls, and the app applies the loss, keeps
the day's running total, and tells the Keeper when an investigator crosses a threshold. Every
loss is kept in the investigator's history.

The mechanics are in `15-sanity.md`. This spec says which of them the first version builds.

---

## 1. Goals and limits

**In the first version**

- A check for one investigator or several, with the Keeper's two loss amounts. One check holds
  one target per investigator, which is this spec's answer to open question 71.
- The Sanity roll, the loss roll and the INT roll, each typed in or rolled by the server.
- The three thresholds: temporary, indefinite and permanent insanity.
- The rule that an investigator in a bout of madness loses nothing.
- The rule that an investigator who is already insane starts a new bout on any loss.
- A day reset the Keeper triggers. Nothing resets by itself (open question 67).
- Phobias and manias as text the Keeper types.
- Sanity awards from the Keeper.

**Left out**

- Getting used to a horror: the per-source limits in `15-sanity.md` §8.
- The Cthulhu Mythos gain from going insane, and the optional halving rule (§7.2, §7.3).
- The monthly recovery rolls and self-help (§10).
- The tables of what happens in a bout of madness. They ship empty, as the project rules
  require, and the Keeper narrates.
- Timers. A bout or a temporary insanity ends when the Keeper ends it.
- Any change to who controls an investigator during a bout of madness. The table settles that,
  and the app's permissions stay as they are (open question 70).

---

## 2. The steps of one check

A check is not one action. It waits on a person up to three times, so the server keeps each
target's progress and a phone can pick up where it left off after a dropped connection.

```
called
  │
  ├─ in a bout of madness? ─── yes ──► skipped (no roll, no loss)
  │
  ▼
awaiting the Sanity roll
  │   pass ──► loss is the pass amount
  │   fail ──► loss is the fail amount
  │   fumble ► loss is the largest the fail amount can be; no loss roll
  ▼
awaiting the loss roll        (skipped when the amount is a plain number or a fumble)
  │
  ▼
loss applied ──► thresholds checked (§4)
  │
  ├─ needs an INT roll? ─ yes ─► awaiting the INT roll ──► done
  └─ no ──────────────────────────────────────────────► done
```

A failed Sanity roll also means the investigator does something involuntary, which the Keeper
narrates. The app shows the Keeper a reminder and does not wait for it (open question 69).

When a bout of madness ends and the thing that caused it is still in front of the investigator,
the rules call for the check again (`15-sanity.md` §12). The Keeper calls a new check. The app
does not, because it does not know what is still in the room.

---

## 3. The rolls

**The Sanity roll** is a d100 against **current** Sanity. It has no difficulty level. It cannot
be pushed and Luck cannot be spent on it (`15-sanity.md` §2). It is stored in the `rolls` table
with the subject kind `sanity`, which `07-roll-recording.md` already excludes from both.

Its fumble threshold follows the usual rule against current Sanity. A 01 has no special effect
here.

**The loss amounts** are written the way the game writes them, as two expressions for pass and
fail, such as `0` and `1D4`. An expression is a whole number, or dice with an optional plus or
minus: `2`, `1D6`, `2D6+1`. The `D` can be written in either case. A small parser turns one into
a value that can report its smallest and largest result and can be rolled.

**The loss roll.** If the amount is a plain number, nothing is rolled. Otherwise the player rolls
the dice and types the total, or asks the server to roll. A typed total must lie between the
smallest and largest the expression can give.

**The INT roll** is an ordinary roll against the INT characteristic at regular difficulty, with
one difference: Luck and pushing are both off. Here success is the bad result, because it means
the investigator understood what they saw. The roll is recorded with `allow_luck` and
`allow_push` both off (`07-roll-recording.md` §3).

**Loss with no roll.** Some sources cost Sanity automatically. The Keeper ticks "no roll", and
every target goes straight to the fail amount.

---

## 4. Applying a loss

One pure function does this. It takes the investigator's current Sanity, the day's loss so far,
the day's limit, their open conditions and the loss, and returns the new numbers and what
happened. It needs no database.

A loss of 0 changes nothing and checks nothing.

Otherwise Sanity goes down by the loss, stopping at 0, and the day's loss goes up by the same
amount. Then the thresholds are checked, **most severe first** (`15-sanity.md` §5.4):

1. **Sanity is 0.** Permanent insanity. Nothing else is checked.
2. **The day's loss has reached the day's limit**, and the investigator is not already
   indefinitely insane. Indefinite insanity, with a bout of madness. There is no INT roll. An
   investigator who was temporarily insane becomes indefinitely insane here.
3. **The investigator was already insane**, temporarily or indefinitely. A new bout of madness
   starts, whatever the size of the loss.
4. **This one loss was 5 or more.** An INT roll is due. If it succeeds, temporary insanity with a
   bout of madness. If it fails, the memory is repressed and nothing more happens.
5. Otherwise, nothing.

**The day's limit** is a fifth of the investigator's Sanity, rounded down, taken when the day is
reset. It does not move as Sanity drops during the day. `15-sanity.md` §5.2 explains why a
moving limit is worse, and open question 65 records the choice.

**A limit of 0.** An investigator with 4 Sanity or less would have a limit of 0 and go
indefinitely insane on any loss at all. This version sets the limit to at least 1. Open
question 66.

**Conditions this feature adds** to the list in `06-live-sheet-and-play-state.md`:
`bout_of_madness`, `temporary_insanity`, `indefinite_insanity`, `permanent_insanity`.

---

## 5. Data

```sql
ALTER TABLE character_state
    ADD COLUMN san_day_loss  INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN san_day_limit INTEGER NOT NULL DEFAULT 1;

CREATE TABLE sanity_checks (
    id          UUID PRIMARY KEY,
    campaign_id UUID        NOT NULL REFERENCES campaigns (id),
    called_by   UUID        NOT NULL REFERENCES users (id),
    loss_pass   TEXT        NOT NULL,     -- the expression as the Keeper typed it
    loss_fail   TEXT        NOT NULL,
    skip_roll   BOOLEAN     NOT NULL DEFAULT FALSE,
    note        TEXT,                     -- what they saw; Keeper only
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    closed_at   TIMESTAMPTZ
);

CREATE TABLE sanity_check_targets (
    check_id     UUID    NOT NULL REFERENCES sanity_checks (id) ON DELETE CASCADE,
    character_id UUID    NOT NULL REFERENCES characters (id),
    -- 'awaiting_roll' | 'awaiting_loss' | 'awaiting_int' | 'done' | 'skipped' | 'voided'
    step         TEXT    NOT NULL,
    san_roll_id  UUID    REFERENCES rolls (id),
    loss         INTEGER,
    int_roll_id  UUID    REFERENCES rolls (id),
    -- 'none' | 'repressed' | 'temporary' | 'indefinite' | 'permanent' | 'new_bout'
    outcome      TEXT,
    PRIMARY KEY (check_id, character_id)
);

-- Phobias and manias. They outlast the insanity that caused them.
CREATE TABLE character_traits (
    id           BIGSERIAL PRIMARY KEY,
    character_id UUID   NOT NULL REFERENCES characters (id),
    kind         TEXT   NOT NULL,          -- 'phobia' | 'mania'
    name         TEXT   NOT NULL,
    note         TEXT,
    added_by_event   BIGINT NOT NULL REFERENCES play_events (id),
    removed_by_event BIGINT REFERENCES play_events (id)
);
```

`san_day_limit` is set when the play state is created, from the starting Sanity, and again at
every day reset.

The live sheet in `06-live-sheet-and-play-state.md` §7 gains two fields inside `san`, for the
owner and the Keeper: `dayLoss` and `dayLimit`.

Every loss appends a `sanity.lost` event to `play_events` with the before and after values, as
`06-live-sheet-and-play-state.md` §3 requires. Its `changes` cover both numbers it moved, `san`
and `san_day_loss`, so that undoing it puts both back. That list of events is the Sanity
history.

---

## 6. Endpoints

| Method and path | Who | What it does |
|---|---|---|
| `POST /campaigns/:id/sanity-checks` | Keeper | Body: `lossOnPass`, `lossOnFail`, `characterIds` or `"all"`, `skipRoll?`, `note?`. Creates the check and one target per investigator. A target in a bout of madness starts at `skipped`. So does one who is dead or permanently insane. |
| `POST …/sanity-checks/:checkId/targets/:characterId/roll` | owner or Keeper | The Sanity roll. Dice fields as in `07-roll-recording.md` §4. |
| `POST …/sanity-checks/:checkId/targets/:characterId/loss` | owner or Keeper | The loss roll: `source`, and `value` when declared. Applies the loss. |
| `POST …/sanity-checks/:checkId/targets/:characterId/int-roll` | owner or Keeper | The INT roll, when one is due. |
| `POST …/sanity-checks/:checkId/targets/:characterId/void` | Keeper | Undoes one investigator's result: restores Sanity and the day's loss, ends the conditions it started, and marks the target voided. Allowed under the rule in `06-live-sheet-and-play-state.md` §6: nothing later changed the same numbers. |
| `POST …/sanity-checks/:checkId/close` | Keeper | Ends the check. Targets that never rolled lose nothing. |
| `POST /campaigns/:id/day-reset` | Keeper | For every attached investigator: day's loss to 0, day's limit to a fifth of current Sanity. Written as one event per investigator, so the undo rule can be checked one investigator at a time. |
| `POST …/investigators/:characterId/sanity/award` | Keeper | Raises Sanity by `amount`, never above the maximum. |
| `POST …/investigators/:characterId/traits` | Keeper | Adds a phobia or mania. |
| `DELETE …/investigators/:characterId/traits/:traitId` | Keeper | Removes one. |

Each step answers with the target's new step and, where a loss was applied, the outcome from §4.
A step sent out of order is refused with 409. Ending a bout or a temporary insanity uses the
condition commands in `06-live-sheet-and-play-state.md` §4. A Sanity award is undone with the
void route in §6 of the same document.

**Maximum Sanity.** Sanity can never rise above 99 minus the investigator's Cthulhu Mythos
skill. If that skill rises and the maximum drops below current Sanity, current Sanity is pulled
down to it. That drop is not a loss: it does not add to the day's loss and it triggers nothing
(`15-sanity.md` §1).

---

## 7. Who sees what

| Data | Keeper | The investigator's owner | Other players |
|---|---|---|---|
| That a check was called | yes | yes | no |
| The Keeper's note about the source | yes | no | no |
| The two loss amounts | yes | their own, once they have rolled | no |
| The roll, the loss, the outcome | yes | their own | no |
| Insanity conditions, phobias and manias | yes | their own | no |

A player sees only the loss amount that applies to them, and only after their Sanity roll. Seeing
both in advance would tell them how bad the thing is before their investigator has looked at it.

Other players learn nothing from the app. They find out at the table, from how their companion
behaves.

`07-roll-recording.md` §9 sends the outcome of every roll to the whole room. The Sanity roll and
the INT roll are the exception: they are recorded without that public message.

**Live messages:** `sanity.check.called` to each target and the Keeper, `sanity.check.step` to
the target's owner and the Keeper after each step, and `state.changed` from
`06-live-sheet-and-play-state.md` when a loss lands. `sanity.check.closed` goes to the same
people when the Keeper closes the check.

A target that still has a step to take appears in its owner's pending list
(`07-roll-recording.md` §7), which is how a phone picks the check up again after a dropped
connection.

---

## 8. Behaviours to test

**The expression parser**

- `0`, `3`, `1D6`, `2D6+1` and `1D10-1` parse. `D6`, `1D`, `1D0` and `two` do not.
- `1d6` parses to the same value as `1D6`.
- `2D6+1` has a smallest result of 3 and a largest of 13.
- A minus that could give a negative result has a smallest result of 0.

**The loss function**, with cases from `15-sanity.md` §12

- A loss of 0 changes nothing and does not add to the day's loss.
- A loss of exactly 5 calls for an INT roll. A loss of 4 does not.
- A loss of 5 that brings Sanity to 0 is permanent insanity, with no INT roll.
- Five losses of 2 against a limit of 10 cause indefinite insanity on the fifth.
- A loss that reaches the day's limit and is also 5 or more is indefinite insanity, with no INT
  roll.
- An investigator who is already insane starts a new bout on a loss of 1.
- A temporarily insane investigator whose day's loss reaches the limit becomes indefinitely
  insane.
- Sanity never goes below 0.
- A day's limit is never less than 1.

**The flow**

- A target in a bout of madness is skipped and loses nothing.
- A fumbled Sanity roll applies the largest fail amount with no loss roll.
- A plain-number amount is applied with no loss roll.
- A typed loss outside the expression's range is refused.
- An INT roll that succeeds gives temporary insanity. One that fails gives `repressed`.
- Luck cannot be spent on the Sanity roll or the INT roll, and neither can be pushed.
- A step sent out of order is refused and changes nothing.
- The loss step sent twice applies the loss once.
- A player cannot roll for another player's target.
- A player with no target in a check gets 404 for every route under it, the same answer as
  for a check that does not exist.
- A day reset sets the limit from current Sanity, not starting Sanity.
- Voiding a result restores Sanity and the day's loss and ends the insanity it caused.
- Voiding a result is refused when a later loss changed Sanity again.
- An award never raises Sanity above 99 minus Cthulhu Mythos.
- A player never receives the fail amount before their own Sanity roll.

---

## 9. Order of work

1. The expression parser and the loss function, with their tests.
2. The migration, and a check for one investigator: call, roll, loss, apply. This is the smallest
   slice from the roadmap.
3. The Sanity history on the phone, read from `play_events`.
4. The INT roll and temporary insanity.
5. The day's loss, the day's limit, the reset, and indefinite insanity.
6. Bouts of madness: the skip on entry, and the new bout for an investigator who is already
   insane.
7. Checks for several investigators at once.
8. Voiding one investigator's result.
9. Awards, phobias and manias.

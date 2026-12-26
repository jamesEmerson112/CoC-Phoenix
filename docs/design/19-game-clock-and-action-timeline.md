# Game Clock and Action Timeline

**Status:** built on 2026-12-25. The server side is tested, and §7 says exactly what its builder
checked. Both pages were then checked in a browser with the other features of that day, and
`15-play-table-slice.md` §10 says what was seen.

This page covers three things: the campaign's game clock, the lines in a story file that use it,
and the action timeline that takes the place of rounds and turns in a fight. §6 lists every
default for the owner to confirm.

---

## 1. The game clock

Each campaign has a day and a time. The Keeper's screen has a CLOCK window with the buttons +1 MIN,
+10 MIN, +30 MIN, +1 H and +6 H, and two fields that set an exact day and time. Each change writes
a line to the feed, such as "The clock moved 30 minutes to 17:45 on day 1."

The phones show the day and the time at the top. A switch in the CLOCK window hides it from them.

---

## 2. Timed events and time costs in a story file

Every story that was valid before is still valid, and means the same.

### A timed event

```markdown
- At **18:00** [The weir gives way](#the-flood) From wherever they are.
- At **day 2, 06:30** [The mail boat comes](#the-pier)
```

The time uses the 24-hour clock. A line without a day means day 1. The text after the link is a
remark for the Keeper and may be left out. The line can stand before the first node, in the head of
a stage or inside a node, and it counts wherever the table is.

The CLOCK window lists coming events with how long is left. When an event is due, the Keeper's
screen shows it with a button that moves the table to its node. The table never moves by itself. A
due event stays listed until the Keeper goes to it or dismisses it. The server remembers which are
done, and a done event can be listed again.

The compiler doesn't warn that a timed event's node is unreachable. It does warn about a line that
looks like a timed event with a mistyped time, and about the same event written twice.

### A time cost

```markdown
- [Search the ticket hut](#the-ticket-hut) (30 min) The lock is stiff.
```

The mark comes straight after the link. `(1 h 30 min)` and `(2 hours)` work too, up to one week.
Clicking the action in the Keeper's screen moves the table, advances the clock and writes a feed
line. A second click on the same action after the table has moved costs nothing more. Only the
actions of a node carry a cost. The results of a roll do not. The story's diagram does not draw
timed events.

---

## 3. The action timeline

An encounter has its own clock, counted in seconds and shown to a tenth. There are no rounds. Each
actor has a speed, and acts once every `K / speed` seconds. With K at 500, speed 50 acts every
10 seconds and speed 150 every 3.3 seconds, so the faster one acts three times as often.

1. **START AN ENCOUNTER** adds every investigator at the table. An investigator's speed is the
   Dexterity on the frozen sheet. The Keeper adds other actors by name and speed, and can change
   any speed during the encounter.
2. The TIMELINE window lists the actors by their next action, soonest first. A tie goes to the
   higher speed, and then to the name.
3. **NEXT** jumps to the next action. **RUN** lets the clock run in real time until **PAUSE**. By
   default the clock also stops by itself when an action comes due.
4. A due actor is marked. **DONE** schedules its next action one interval from now. **SLOW ACTION**
   is pressed in place of DONE and costs two intervals. **DELAY** pushes the next action back.
   **REMOVE** takes the actor out, and needs a second click.
5. **END THE ENCOUNTER** also needs a second click. It adds the encounter's whole minutes to the
   game clock.

A phone shows YOUR ACTION when its own investigator is due, how long until they act, and the next
few actors in order.

An actor that is hidden from the phones appears there as `???`. Its name, speed, id and time are
never sent. A phone can still tell something from what it does get: the hidden actor's place in the
order, whether it is due, and the moment the clock stops for it, which is announced up to three
real seconds ahead so that the phone's own count does not run past it.

---

## 4. How the clock is kept

The server stores what the encounter's clock showed when it last changed, and when it began to run
from there. It works out the current time from those on every read, so closing a page or restarting
the server doesn't disturb it. Every change first stores the time shown at that moment. Without
that, a clock that had stopped at a due action would leap forward after DONE.

The pages count on between two replies of the server and are corrected by each reply. The running
numbers are written separately from the rest of the window, so they don't make it redraw.

The rules are pure functions in `backend/src/clock.rs`. The routes are in
`backend/src/routes/clock.rs`, and the tables in `backend/migrations/0009_table_clock.sql`.

---

## 5. Routes and fields

Every route is under `/table/campaigns/:id` and needs the Keeper's key.

| Route | Body |
| --- | --- |
| `PUT /clock` | `day`, `time` |
| `POST /clock/advance` | `minutes`, 1 to 10080 |
| `PUT /clock/settings` | any of `onPhones`, `actionK`, `slowFactor`, `delaySeconds`, `defaultSpeed`, `phoneActors`, `runRate`, `pauseOnDue` |
| `POST /clock/events` | `key`, `action` (`dismiss` or `restore`) |
| `POST /node` | `nodeId`, and optionally `via` with `from` and `exit`, or with `event` |
| `POST /encounter` | none; starts one |
| `DELETE /encounter` | none; ends it and replies `elapsedMs`, `minutesAdded`, `clock` |
| `POST /encounter/next`, `/encounter/run`, `/encounter/pause` | none |
| `POST /encounter/actors` | `name`, `speed`, `hidden`, or `investigatorId` |
| `PATCH /encounter/actors/:actor` | `speed`, `hidden` |
| `DELETE /encounter/actors/:actor` | none |
| `POST /encounter/actors/:actor/done` | `slow` |
| `POST /encounter/actors/:actor/delay` | `seconds`, 0.1 to 600 |

The Keeper's snapshot, `GET /table/campaigns/:id`, gained two fields.

- `clock`: `day`, `time`, the eight settings above, and `events`. Each event has `key`, `day`,
  `minute`, `time`, `label`, `target`, `remark`, `line`, `state` (`coming`, `due`, `gone` or
  `dismissed`) and `inMinutes`.
- `encounter`: null, or `id`, `nowMs`, `running`, `runningSince`, `actors` and `waiting`. Each actor
  has `id`, `investigatorId`, `name`, `speed`, `intervalMs`, `nextMs`, `due`, `actions` and
  `hidden`. `waiting` lists the investigators at the table who are not in the encounter, each with
  `investigatorId` and `name`.

The phone's snapshot, `GET /table/play/:id`, gained the same two names with less in them.

- `clock`: `day` and `time`, or null while the Keeper hides it.
- `encounter`: null, or `id`, `nowMs`, `running`, `runningSince`, `rate`, `stopsAtMs`, `mine`
  (`nextMs`, `due`) and `next`. Each entry of `next` has `name`, `me`, `speed`, `nextMs` and `due`.

A request that doesn't fit the moment is refused with status 409: NEXT while an action is due, DONE
for an actor who is not due, or a second open encounter.

---

## 6. Defaults to confirm

These are stored for each campaign. The TIMELINE and CLOCK windows change them.

| Setting | Default | Meaning |
| --- | --- | --- |
| `onPhones` | on | the phones see the day and the time |
| `actionK` | 500 | seconds between actions = K / speed |
| `slowFactor` | 2 | intervals that a slow action costs |
| `delaySeconds` | 5 | what the DELAY button adds |
| `defaultSpeed` | 50 | speed offered for a new actor, and used for a sheet without Dexterity |
| `phoneActors` | 4 | how many of the next actors a phone lists |
| `runRate` | 1 | encounter seconds in one real second while running |
| `pauseOnDue` | on | the clock stops when an action comes due |

These are choices in the code.

- A new campaign starts at noon on day 1.
- An event that was done stays done after the story is imported again, as long as its day, time and
  node are unchanged, and also when the clock is set back.
- An actor's first action comes one interval after it joins, so the fastest acts first.
- An actor the Keeper adds is hidden from the phones. An investigator is not.
- DONE counts the next interval from the moment it is pressed on the encounter's clock.
- A delay of an action that is already due counts from now.
- When a speed changes, the part of the wait that is left shrinks or grows in proportion. A new K
  counts from each actor's next completed action.
- After DONE the clock stays stopped until RUN or NEXT.
- NEXT leaves the clock stopped, and is refused while anyone is due. RUN is refused then too, unless
  `pauseOnDue` is off.
- Ending an encounter adds its time to the game clock, rounded down to whole minutes. A fight of
  50 seconds adds nothing.
- An investigator who joins the table during an encounter is added with a button, not by itself.

---

## 7. What was checked

**Tests.** `cargo test` passes 234 tests: the 209 from before and 25 new ones. Four of the new
tests drive the routes against a live Postgres database.

**Existing stories.** The compiler from before this change and the new one gave the same result for
the three stories in `backend/content/`.

**The running server, with curl.** An invented story was imported and two finished characters
joined. A 30-minute action moved the clock from 12:00 to 12:30. An event at 13:00 became due and
the table stayed where it was until the event's button was used. In an encounter with speeds of 50,
50 and 150, the actors took 5, 5 and 15 actions. No phone reply in that run held the hidden actor's
name or speed. The running clock stopped by itself at a due action and did not leap after SLOW
ACTION. Ending after 84.2 seconds added one minute to the game clock.

**The pages' running numbers.** The scripts of both pages were run in Node against simulated
replies up to 0.4 seconds late. The clock never stepped back and never passed a due action.

**The pages' scripts, in Node.** Both complete pages' scripts were also run against the running server
with a small stand-in for the browser's page. The run pressed the buttons of a whole encounter: start,
add, NEXT, DELAY, DONE, RUN, the numbers, HIDDEN, REMOVE and END. The phone showed `???` for the hidden
actor, YOUR ACTION when its investigator was due, and no banner after DONE. The windows also appeared
for a browser that had saved its window places before CLOCK and TIMELINE existed.

**Not checked.** Neither page was opened in a real browser or on a phone, so the layout, the look of
the YOUR ACTION banner and real clicks and typing are untested.

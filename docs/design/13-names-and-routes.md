# Names and Routes — One List Across the Feature Specs (draft)

**Status:** draft for review, 2026-12-24. Nothing here is built.

Specs `04` to `11` each define routes, live messages, event kinds, conditions and settings. Those
names have to agree with each other, and a name used in two specs has to mean one thing. This
document puts every one of them in a single place.

It is an index. Each spec is the authority on what its own names mean, and this file says where
to look. When a spec changes a name, this file changes with it.

Writing it found two clashes, both now fixed in the specs. `05` used `/campaigns/:id/characters`
where every later spec used `/campaigns/:id/investigators`. And `/campaigns/:id/events` was the
live stream in `05` and the play log in `06`.

---

## 1. Conventions

- **A character** is what an account owns. **An investigator** is a character attached to a
  campaign. Routes outside a campaign say `characters`. Routes inside one say `investigators`.
- **An event** is a row in the play log, `play_events`. **A message** is something sent down the
  live stream. They are different things with different names, even when one causes the other.
- **Routes that change something are commands**, named for what happened: `damage`, `void`,
  `close`. Nothing sets a number directly, apart from the Keeper's `correction`.
- **A caller who may not see a thing gets 404**, the same as if it did not exist. 401 is only for
  a request with no session at all.
- **A campaign member who may see a thing and may not do the action gets 403.** A player who
  calls a Keeper-only route is the usual case (`05-campaign-room.md` §6). The 404 rule above
  comes first: a player with no target in a Sanity check gets 404 for that check.
- **Event kinds and message types** are lower case, with dots between the parts: the thing first,
  what happened to it second.
- **JSON fields** are camelCase and unknown fields are refused, as in the existing backend.

---

## 2. Routes

"Owner" means the account that owns the character. "Keeper" means the Keeper of the campaign in
the path. "Member" means anyone in that campaign.

### Accounts and characters

| Method and path | Who | Spec |
|---|---|---|
| `POST /auth/register` | anyone | `04` |
| `POST /auth/login` | anyone | `04` |
| `POST /auth/logout` | anyone | `04` |
| `GET /auth/me` | any session | `04` |
| `POST /auth/password` | registered | `04` |
| `POST /characters` | anyone; makes a guest if there is no session | `04` |
| `GET /characters` | any session | `04` |
| `GET /characters/:id` | owner, or the Keeper of the campaign it is in | `04`, `05` |
| `PATCH /characters/:id` | owner | `04` |
| `POST /characters/:id/roll` | owner | `04` |
| `POST /characters/:id/finalize` | owner | `04` |
| `GET /content/careers`, `/hobbies`, `/skills` | anyone | existing |
| `GET /health` | anyone | existing |
| `POST /characters/:id/share-links` | owner, registered | `11` |
| `GET /characters/:id/share-links` | owner | `11` |
| `DELETE /characters/:id/share-links/:linkId` | owner | `11` |
| `GET /shared/:token` | anyone with the link | `11` |

### The campaign

| Method and path | Who | Spec |
|---|---|---|
| `POST /campaigns` | registered | `05` |
| `GET /campaigns` | registered | `05` |
| `POST /campaigns/join` | registered | `05` |
| `GET /campaigns/:id` | member | `05` |
| `PATCH /campaigns/:id` | Keeper | `05`, `07` for `rules` |
| `POST /campaigns/:id/code` | Keeper | `05` |
| `POST /campaigns/:id/archive` | Keeper | `05` |
| `DELETE /campaigns/:id/members/:userId` | Keeper, or that member | `05` |
| `POST /campaigns/:id/investigators` | member, for their own character | `05` |
| `DELETE /campaigns/:id/investigators/:characterId` | owner or Keeper | `05` |
| `GET /campaigns/:id/stream` | member | `05` |
| `GET /campaigns/:id/pending` | member | `07` |

### One investigator in play

Every path here starts with `/campaigns/:id/investigators/:characterId`.

| Method and path | Who | Spec |
|---|---|---|
| `GET` (nothing after the prefix) | member; filtered for other players | `06` |
| `GET …/events` | owner or Keeper | `06` |
| `POST …/damage` | Keeper | `06` |
| `POST …/healing` | Keeper | `06` |
| `POST …/magic-points/spend` | owner or Keeper | `06` |
| `POST …/magic-points/restore` | Keeper | `06` |
| `POST …/luck/award` | Keeper | `06` |
| `POST …/conditions` | Keeper | `06` |
| `DELETE …/conditions/:key` | Keeper | `06` |
| `POST …/correction` | Keeper | `06` |
| `POST …/rolls` | owner or Keeper | `07` |
| `POST …/sanity/award` | Keeper | `08` |
| `POST …/traits` | Keeper | `08` |
| `DELETE …/traits/:traitId` | Keeper | `08` |
| `POST …/marks` | Keeper | `09` |
| `DELETE …/marks/:skillId` | Keeper | `09` |
| `POST …/skills/:skillId/award` | Keeper | `09` |

### Things the whole table takes part in

Every path here starts with `/campaigns/:id`.

| Method and path | Who | Spec |
|---|---|---|
| `GET …/events` | Keeper | `06` |
| `POST …/events/:eventId/void` | Keeper | `06` |
| `POST …/rolls/:rollId/luck` | owner | `07` |
| `POST …/rolls/:rollId/push` | owner or Keeper | `07` |
| `POST …/rolls/:rollId/void` | Keeper | `07` |
| `POST …/roll-requests` | Keeper | `07` |
| `POST …/roll-requests/:requestId/close` | Keeper | `07` |
| `POST …/sanity-checks` | Keeper | `08` |
| `POST …/sanity-checks/:checkId/targets/:characterId/roll` | owner or Keeper | `08` |
| `POST …/sanity-checks/:checkId/targets/:characterId/loss` | owner or Keeper | `08` |
| `POST …/sanity-checks/:checkId/targets/:characterId/int-roll` | owner or Keeper | `08` |
| `POST …/sanity-checks/:checkId/targets/:characterId/void` | Keeper | `08` |
| `POST …/sanity-checks/:checkId/close` | Keeper | `08` |
| `POST …/day-reset` | Keeper | `08` |
| `POST …/improvement-phases` | Keeper | `09` |
| `GET …/improvement-phases/:phaseId` | member; a player sees their own steps | `09` |
| `POST …/improvement-phases/:phaseId/steps/:characterId/:skillId/roll` | owner or Keeper | `09` |
| `POST …/improvement-phases/:phaseId/steps/:characterId/:skillId/gain` | owner or Keeper | `09` |
| `POST …/improvement-phases/:phaseId/steps/:characterId/:skillId/reward` | owner or Keeper | `09` |
| `POST …/improvement-phases/:phaseId/close` | Keeper | `09` |

### A chase

Every path here starts with `/campaigns/:id/chases`.

| Method and path | Who | Spec |
|---|---|---|
| `POST` (nothing after the prefix) | Keeper | `10` |
| `GET …/:chaseId` | member; filtered for players | `10` |
| `POST …/:chaseId/locations`, `PATCH …/:chaseId/locations/:locationId`, `DELETE …/:chaseId/locations/:locationId` | Keeper | `10` |
| `POST …/:chaseId/obstacles`, `PATCH …/:chaseId/obstacles/:obstacleId`, `DELETE …/:chaseId/obstacles/:obstacleId` | Keeper | `10` |
| `POST …/:chaseId/participants`, `PATCH …/:chaseId/participants/:pid`, `DELETE …/:chaseId/participants/:pid` | Keeper | `10` |
| `POST …/:chaseId/participants/:pid/speed-roll` | owner or Keeper | `10` |
| `POST …/:chaseId/start` | Keeper | `10` |
| `POST …/:chaseId/participants/:pid/move` | owner or Keeper | `10` |
| `POST …/:chaseId/participants/:pid/move/resolve` | owner or Keeper | `10` |
| `POST …/:chaseId/participants/:pid/cautious` | owner or Keeper | `10` |
| `POST …/:chaseId/participants/:pid/help` | owner or Keeper | `10` |
| `POST …/:chaseId/participants/:pid/spend` | owner or Keeper | `10` |
| `POST …/:chaseId/participants/:pid/stop` | owner or Keeper | `10` |
| `POST …/:chaseId/next-round` | Keeper | `10` |
| `POST …/:chaseId/end` | Keeper | `10` |

**A gap this list shows.** Rolls, Sanity checks and roll requests have no route to read one by
its id. A phone gets them from the room messages, the investigator's history and the pending
list. That is enough for the screens in `12-screens.md`. A read by id is the first thing to add
if a screen turns out to need one.

---

## 3. Live messages

These go down `GET /campaigns/:id/stream`. The audience rules are in `05-campaign-room.md` §8.3.
"Owner" here means the owner of the investigator the message is about.

| Type | Audience | Spec |
|---|---|---|
| `member.joined` | everyone | `05` |
| `member.left` | everyone | `05` |
| `member.connected` | everyone | `05` |
| `investigator.attached` | everyone | `05` |
| `investigator.detached` | everyone | `05` |
| `campaign.updated` | everyone | `05` |
| `resync` | one phone | `05` |
| `state.changed` | owner and Keeper | `06` |
| `investigator.status` | everyone | `06` |
| `roll.requested` | the targeted players and the Keeper | `07` |
| `roll.request.closed` | the targeted players and the Keeper | `07` |
| `roll.recorded` | the roller and the Keeper | `07` |
| `roll.public` | everyone | `07` |
| `roll.changed` | as `roll.recorded`, and a public form to everyone | `07` |
| `sanity.check.called` | each target's owner and the Keeper | `08` |
| `sanity.check.step` | the target's owner and the Keeper | `08` |
| `sanity.check.closed` | each target's owner and the Keeper | `08` |
| `mark.changed` | owner and Keeper | `09` |
| `improvement.started` | the owner of each investigator taking part, and the Keeper | `09` |
| `improvement.step` | the step's owner and the Keeper | `09` |
| `improvement.closed` | as `improvement.started` | `09` |
| `chase.updated` | everyone gets the public view; the Keeper gets the full one | `10` |

A message tells a phone that something changed. The snapshot, the live sheet and the pending list
say what is true. A phone that has just reconnected reads those three and ignores what it missed.

---

## 4. Event kinds

These are the values of `play_events.kind`. A kind in **bold** is named in a spec. The others are
proposed here so that the list is complete, and can be renamed freely before any code exists.

The third column matters for undo. `06-live-sheet-and-play-state.md` §6 lets the Keeper void an
event only if nothing later changed the same numbers, so every kind has to say which numbers it
changes.

| Kind | Spec | Numbers and conditions it changes |
|---|---|---|
| `investigator.attached` | `05`, `06` | Creates the play state on first attach. |
| `investigator.detached` | `05` | None. |
| **`damage.applied`** | `06` | `hp`; may start `major_wound`, `prone`, `unconscious`, `dying`, `dead`. |
| `healing.applied` | `06` | `hp`; may end `unconscious`. |
| `mp.spent` | `06` | `mp`. |
| `mp.restored` | `06` | `mp`. |
| `luck.awarded` | `06` | `luck`. |
| `condition.started` | `06` | One condition, by hand. |
| `condition.ended` | `06` | One condition, by hand. |
| `state.corrected` | `06` | The one number the Keeper set. |
| **`event.voided`** | `06` | Whatever the voided event changed, put back. |
| `roll.recorded` | `07` | None. |
| `roll.voided` | `07` | None by itself. A refund follows as its own event. |
| **`luck.spent`** | `07` | `luck`. |
| **`luck.refunded`** | `07` | `luck`. |
| **`sanity.lost`** | `08` | `san`, `san_day_loss`; may start an insanity condition and `bout_of_madness`. |
| `sanity.int_resolved` | `08` | May start `temporary_insanity` and `bout_of_madness`. |
| `sanity.result_voided` | `08` | `san`, `san_day_loss`, and the conditions the result started. |
| `sanity.awarded` | `08` | `san`. |
| `sanity.day_reset` | `08` | `san_day_loss`, `san_day_limit`. One event per investigator. |
| `trait.added` | `08` | A phobia or mania. |
| `trait.removed` | `08` | A phobia or mania. |
| **`mark.set`** | `09` | A mark, by hand. |
| `mark.cleared` | `09` | A mark, by hand. |
| `skill.improved` | `09` | A row in `skill_growth`; `san` when the reward for reaching 90 follows. |
| `skill.awarded` | `09` | A row in `skill_growth`; `san` if a Cthulhu Mythos award lowers the maximum below it. |
| `luck.recovered` | `09` | `luck`. |
| `chase.changed` | `10` | Nothing on the investigator. The payload says what happened in the chase. |

**One event per investigator.** A day reset touches every investigator in the campaign. It is
written as one event each, not one for the campaign, so that the undo rule can be checked by
looking at one investigator's events alone.

**A mark earned by a roll has no event of its own.** It points at the `roll.recorded` event.

---

## 5. Conditions

These are the values of `character_conditions.key`.

| Key | Spec | Started by | Ended by | Other players see it |
|---|---|---|---|---|
| `major_wound` | `06` | One blow of at least half the maximum hit points. | The Keeper. | no |
| `prone` | `06` | A major wound. | The Keeper. | no |
| `unconscious` | `06` | Hit points reaching 0. | Healing above 0 when not dying, or the Keeper. | yes |
| `dying` | `06` | Hit points reaching 0 with a major wound. | The Keeper. | no |
| `dead` | `06` | One blow of at least the maximum hit points, or the Keeper. | A void or a correction. | yes |
| `bout_of_madness` | `08` | Temporary or indefinite insanity starting, or a loss while already insane. | The Keeper. | no |
| `temporary_insanity` | `08` | A loss of 5 or more and a successful INT roll. | The Keeper. | no |
| `indefinite_insanity` | `08` | The day's loss reaching the day's limit. | The Keeper. | no |
| `permanent_insanity` | `08` | Sanity reaching 0. | A void or a correction. | no |

Phobias and manias are not conditions. They are rows in `character_traits`, because they outlast
the insanity that caused them.

---

## 6. Campaign settings

These are the keys of the `rules` column on `campaigns` (`07-roll-recording.md` §10). The server
fills in the default when a key is missing.

| Key | Default | What it decides | Open question |
|---|---|---|---|
| `luckSpend` | on | Whether Luck can be spent on a roll. | 8 |
| `fumbleBasis` | `difficulty` | Whether the fumble threshold looks at the chance after difficulty, or the base rating. | 1 |
| `bonusDieForfeitsMark` | on | Whether a roll made with a net bonus die gives up its improvement mark. | 13 |
| `alwaysImproveFrom` | 95 | The improvement roll that succeeds whatever the skill's value. | 12 |
| `maxSkillValue` | 99 | The highest a skill can rise. | 16 |
| `luckRecovery` | off | Whether the improvement phase includes a Luck recovery roll. | |

---

## 7. Reserved ids

Two ids mean something to the play code and come from no content pack.

| Id | Where it is used | Spec |
|---|---|---|
| `cthulhu-mythos` | A skill id. It is on no frozen sheet and in no creation catalogue. Its value is the sum of its `skill_growth` rows. | `09` §3.4 |
| `luck` | The skill id of an improvement step, for the optional Luck recovery roll. It is not a skill. | `09` §4.5 |

A content pack must never define a skill with either id.

---

## 8. Tables, in the order they can be created

Each line is one migration. The order is the order of the specs, and each migration depends only
on the ones above it. `backend/migrations/` already holds `0001` to `0003`, so these start at
`0004`. The SQL from all eight specs was loaded in this order into a throwaway Postgres 16
database, on top of those three existing migrations, and it loaded without error.

| Migration | Tables and changes | Spec |
|---|---|---|
| accounts | `users`, `sessions`; a foreign key on `characters.owner_id` | `04` |
| campaigns | `campaigns`, `campaign_memberships`, `campaign_characters` | `05` |
| play state | `character_state`, `play_events`, `character_conditions` | `06` |
| rolls | a `rules` column on `campaigns`; `roll_requests`, `rolls`, `roll_request_targets` | `07` |
| sanity | two columns on `character_state`; `sanity_checks`, `sanity_check_targets`, `character_traits` | `08` |
| improvement | `skill_growth`, `skill_marks`, `improvement_phases`, `improvement_steps` | `09` |
| chases | `chases`, `chase_locations`, `chase_obstacles`, `chase_participants` | `10` |
| share links | `share_links`. Needs only the accounts migration, so it can come at any point after it. | `11` |

The uniqueness rules and range checks in those tables were also tried against that database: 46
cases, each either an insert the spec says must be refused or one it says must be allowed. All 46
behaved as the specs say. That tested the tables. It did not test any handler, because none
exists.

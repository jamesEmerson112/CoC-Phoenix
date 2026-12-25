# Campaign as a Room — Design Spec (draft)

**Status:** draft for review, 2026-12-24. Nothing here is built. This is feature 2 in
`02-feature-roadmap.md`. It needs `04-accounts-and-ownership.md` first.

A campaign is the room a group plays in. The Keeper opens it and gets a short code. Players type
the code on their phones, pick an investigator, and are in. From then on the server can push
changes to every phone in the room.

This spec assumes the answer to open question 129 is "an investigator is in one campaign at a
time". §3 says what changes if it is not.

---

## 1. Goals and limits

**Goals**

- A registered player joins a campaign in three taps: enter code, pick investigator, done.
- The Keeper sees every investigator in the room in full.
- The server can tell every phone in the room that something changed, and never sends a phone
  something its owner may not see.

**Left out on purpose**

- Co-Keepers and spectators. The role column can hold them later.
- Handing the Keeper role to someone else.
- Sessions, scenes and the game clock from `30-session-scene-and-game-time.md`. The room is
  either open on a phone or it is not.
- Chat.

---

## 2. Roles

A role belongs to a membership, not to an account, as
`30-authority-visibility-and-event-log.md` §1.1 requires. The same account can be the Keeper of
one campaign and a player in another.

| Role | How you get it | What it allows |
|---|---|---|
| `keeper` | You created the campaign. Exactly one per campaign. | Everything in the campaign: read every investigator, remove members, change the code, archive. |
| `player` | You joined with the code. | Read the roster. Attach and detach your own investigators. Read and act on your own investigator. |

The Keeper has no investigator in their own campaign. A Keeper who wants to play one creates it
like anyone else and attaches it, and the app does not stop them.

---

## 3. Data

```sql
CREATE TABLE campaigns (
    id          UUID PRIMARY KEY,
    name        TEXT        NOT NULL,
    -- Shown to the Keeper, typed by players. Stored in upper case.
    join_code   TEXT        NOT NULL UNIQUE,
    created_by  UUID        NOT NULL REFERENCES users (id),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- An archived campaign is read-only and refuses new members.
    archived_at TIMESTAMPTZ
);

CREATE TABLE campaign_memberships (
    campaign_id UUID        NOT NULL REFERENCES campaigns (id) ON DELETE CASCADE,
    user_id     UUID        NOT NULL REFERENCES users (id),
    role        TEXT        NOT NULL,
    joined_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (campaign_id, user_id),
    CONSTRAINT campaign_memberships_role_check CHECK (role IN ('keeper', 'player'))
);

-- Exactly one Keeper per campaign.
CREATE UNIQUE INDEX campaign_one_keeper ON campaign_memberships (campaign_id)
    WHERE role = 'keeper';

CREATE TABLE campaign_characters (
    campaign_id  UUID        NOT NULL REFERENCES campaigns (id) ON DELETE CASCADE,
    character_id UUID        NOT NULL REFERENCES characters (id),
    attached_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- NULL while the investigator is in the campaign.
    detached_at  TIMESTAMPTZ,
    PRIMARY KEY (campaign_id, character_id)
);

-- An investigator is in at most one campaign at a time (open question 129).
CREATE UNIQUE INDEX campaign_characters_one_active ON campaign_characters (character_id)
    WHERE detached_at IS NULL;
```

**Why a detached row is kept.** Play history in later features points at an investigator inside a
campaign. Deleting the link would orphan that history. Marking it detached keeps the record and
frees the investigator to join another campaign.

**Coming back to the same campaign.** Because the detached row is kept, attaching an investigator
to a campaign it was in before cannot be a plain insert. The primary key refuses it. The attach
handler has to insert when there is no row and clear `detached_at` when there is one, which in
Postgres is one `INSERT … ON CONFLICT … DO UPDATE` statement.

**If question 129 goes the other way.** Drop the `campaign_characters_one_active` index. Nothing
else in this spec changes. The cost lands in `06-live-sheet-and-play-state.md`, where the current
HP and Sanity would then exist once per campaign for the same investigator.

**Rules the tables cannot express, which the handlers must check**

- Only a **finalized** investigator can be attached. A draft has no frozen sheet to play from.
- Only the investigator's **owner** can attach it, and the owner must be a member.
- A **guest** account cannot create or join a campaign (`04-accounts-and-ownership.md` §2).

---

## 4. The join code

Six characters from an alphabet with the look-alikes removed: no `0` or `O`, no `1`, `I` or `L`.
That leaves 31 symbols and about 890 million codes. Players type it in any case, and the server
upper-cases it before looking it up.

The code is not a password. It is closer to knowing which house the game is at. Three things keep
that safe enough.

- Joining needs a registered account, so every join is tied to a name the Keeper can see.
- The Keeper can remove a member and can replace the code at any time. The old code stops
  working at once.
- Failed code attempts are limited per account, in the same way as sign-in attempts
  (`04-accounts-and-ownership.md` §7).

A join link carries the code in its path, for example `/join/K7WQ3M`, so the Keeper can send one
message to the group chat. Opening it while signed out leads to sign-in and then back to the
join screen.

---

## 5. Who can see what

| Data | Keeper | The investigator's owner | Other players |
|---|---|---|---|
| Campaign name, member list, who is connected | yes | yes | yes |
| An investigator's name, pronouns and career | yes | yes | yes |
| An investigator's full sheet | yes | yes | no |
| The join code | yes | no | no |

Other players see only a name card for each investigator. That matches a table with paper
sheets, where you know who your companions are and not their exact numbers. Whether players
should see more of each other is a table preference. It can become a campaign setting later
without changing the tables.

This is the first place where a request is allowed to read an investigator the caller does not
own. The rule from `04-accounts-and-ownership.md` §5 becomes: **the caller owns it, or the caller
is the Keeper of the campaign it is currently attached to.**

---

## 6. Endpoints

All need a registered session unless noted. Errors use the existing envelope. A caller who is not
a member of a campaign gets 404 for anything under it.

A member who calls a route their role does not allow gets 403 with the code `forbidden`. A
member already knows the campaign and its investigators exist, so that answer gives nothing
away. This rule holds for every later spec: where a table says "Keeper" or "owner or Keeper",
any other member gets 403.

One rule comes before it. **Where the thing itself is hidden from the caller, the answer is
404**, as it is for a non-member. The Sanity check is the case that matters: other players must
not learn that a check was called (`08-sanity-tracker.md` §7), so a player with no target in a
check gets 404 for everything under that check.

**Two words on purpose.** A *character* is the thing an account owns, at `/characters`. An
*investigator* is a character attached to a campaign, at `/campaigns/:id/investigators`. Every
later spec uses the second for anything that happens in play. The live stream is at `/stream`
and not `/events`, because `06-live-sheet-and-play-state.md` uses "event" for a row in the play
log.

| Method and path | Who | What it does |
|---|---|---|
| `POST /campaigns` | registered | Body `{ "name" }`. Creates the campaign, a fresh code, and the caller's `keeper` membership in one transaction. |
| `GET /campaigns` | registered | The caller's campaigns, each with the caller's role. |
| `GET /campaigns/:id` | member | The room snapshot described in §7. |
| `PATCH /campaigns/:id` | keeper | Rename. `07-roll-recording.md` §10 adds the campaign's rule settings to this route. |
| `POST /campaigns/:id/code` | keeper | Replace the join code. |
| `POST /campaigns/:id/archive` | keeper | Make the campaign read-only. |
| `POST /campaigns/join` | registered | Body `{ "code" }`. Adds a `player` membership. Joining a campaign you are already in succeeds and changes nothing. |
| `DELETE /campaigns/:id/members/:userId` | keeper, or the member themself | Removes the membership and detaches that member's investigators. The Keeper cannot remove themself. |
| `POST /campaigns/:id/investigators` | member | Body `{ "characterId" }`. Attaches one of the caller's finalized investigators. Answers 409 if it is active in another campaign. |
| `DELETE /campaigns/:id/investigators/:characterId` | owner or keeper | Marks the link detached. |
| `GET /campaigns/:id/stream` | member | The live stream described in §8. |

`GET /characters` from `04-accounts-and-ownership.md` §5 gains two things for each investigator:
whether it is finalized, and the campaign it is in, if any. The join screen needs both to list
the investigators that are free to join.

---

## 7. The room snapshot

`GET /campaigns/:id` returns everything a phone needs to draw the room, already filtered for the
caller.

```jsonc
{
  "id": "…",
  "name": "The Harrow Files",
  "myRole": "player",
  "joinCode": null,                 // the code for the Keeper, null for everyone else
  "archived": false,
  "members": [
    { "userId": "…", "username": "moss",  "role": "keeper", "connected": true },
    { "userId": "…", "username": "ada",   "role": "player", "connected": false }
  ],
  "investigators": [
    {
      "characterId": "…",
      "ownerUserId": "…",
      "name": "Ada Kowalski",
      "pronouns": "she/her",
      "career": "Funerary Director",
      "sheet": null                 // the full sheet for the Keeper and the owner, null otherwise
    }
  ]
}
```

A field the caller may not see is present and `null`. It is never left out for some callers and
included for others, which is the constant-shape rule in
`30-authority-visibility-and-event-log.md` §3.2.

---

## 8. Live updates

### 8.1 The approach

Phones keep one long-lived connection open to `GET /campaigns/:id/stream`. The server writes
small messages down it as things happen. This is Server-Sent Events: an ordinary HTTP response
that never ends. The browser's built-in `EventSource` reads it and reconnects by itself when the
connection drops, which on a phone is every time the screen locks.

Everything a phone wants to *do* stays an ordinary POST or PATCH. The stream only carries news.

### 8.2 The one rule that keeps this simple

**A message on the stream says that something changed. The snapshot says what is true.**

After any reconnect the phone fetches the snapshot again and redraws. It never tries to work out
what it missed. That removes replay, cursors and sequence numbers from the first version, and it
matches the guidance in `30-authority-visibility-and-event-log.md` §6.4 that a late joiner gets
a snapshot and not a log.

Messages still carry enough data to update the screen without a second request in the common
case. The snapshot is the fallback, not the only path.

### 8.3 Addressing

Every message is published with an audience, chosen by the code that publishes it.

| Audience | Who receives it |
|---|---|
| `everyone` | Every member connected to the campaign. |
| `keeper` | The Keeper only. |
| `user:<id>` | One member, plus the Keeper. |

The filter runs on the server, once per connected phone, before anything is written to that
phone's stream. A phone never receives a message and hides it. When a change means different
things to different people, the publisher sends two messages: a full one to the owner and Keeper,
and a reduced one to everyone.

No message carries a campaign-wide counter. A player who saw number 100 and then 104 would learn
that three hidden things happened (`30-authority-visibility-and-event-log.md` §6.4).

### 8.4 Messages in this feature

| Type | Audience | Data |
|---|---|---|
| `member.joined` | everyone | The member entry from §7. |
| `member.left` | everyone | `userId`. |
| `member.connected` | everyone | `userId`, `connected`. |
| `investigator.attached` | everyone | The name card. The owner and Keeper refetch for the sheet. |
| `investigator.detached` | everyone | `characterId`. |
| `campaign.updated` | everyone | `name`, `archived`. |
| `resync` | one phone | No data. Tells the phone to fetch the snapshot. |

Later features add their own types. This table is the pattern.

### 8.5 How it sits in the server

This is a description of the moving parts, not code.

- The server holds one **hub** in memory: a map from campaign id to a broadcast channel. It lives
  in `AppState` beside the connection pool.
- A handler that changes something commits its database transaction first and publishes to the
  hub second. A message is never sent for a change that was rolled back.
- Each open stream is a task that holds a receiver on its campaign's channel, the member's user
  id and their role. It drops messages not addressed to it and writes the rest.
- A broadcast channel has a fixed buffer. A phone that falls too far behind loses messages, and
  the channel reports that. The stream answers by sending `resync`.
- The stream sends a comment line every 15 seconds or so. Without it, proxies and mobile networks
  close a connection that looks idle.
- **Connected** means the member has at least one open stream. The hub counts streams per member
  and publishes `member.connected` when the count moves between zero and one. This is never
  written to the database.
- Removing a member has to close that member's open streams, or they keep receiving news from a
  room they were removed from.

`axum` has a response type for Server-Sent Events and `tokio` has the broadcast channel. I read
the sources of the versions in `Cargo.lock` to confirm the parts exist, and compiled nothing:

- `axum` 0.7.9 has `axum::response::sse` with `Sse`, `Event` and `KeepAlive`. `KeepAlive` is the
  comment line described above.
- An `Sse` response is built from a stream, and a broadcast receiver is not one. `tokio-stream`
  0.1.19 has `wrappers::BroadcastStream` for exactly this, behind its `sync` feature. The crate
  is already in `Cargo.lock` through other crates, so it would become a direct dependency.
- `tokio::sync::broadcast` needs tokio's `sync` feature. `Cargo.toml` lists `macros`,
  `rt-multi-thread` and `signal`. It would compile today only because other crates switch
  `sync` on, as the manifest of `hyper` does, so add it to the list.

**One server process.** A hub in memory works only while there is a single server. That is right
for this project now. If it ever runs as several processes, the hub is the part to replace, and
Postgres `LISTEN`/`NOTIFY` is the usual next step.

**Several tabs.** Each open tab holds its own stream. MDN's page on `EventSource` warns that
without HTTP/2 a browser allows only six connections to one site across all its tabs. A Keeper
with the campaign open in several tabs can use them up, and then ordinary requests from that
browser wait. A browser talking to the server over plain HTTP uses HTTP/1.1, so local testing is
where this shows up. Behind an HTTPS front that speaks HTTP/2 the limit is far higher. Until then
the answer is one tab per campaign, and the page can say so when it notices a second one.

---

## 9. Behaviours to test

**Membership**

- Creating a campaign makes the creator its only Keeper.
- A guest cannot create or join a campaign.
- Joining with a code in lower case works.
- Joining twice leaves one membership.
- Joining an archived campaign is refused.
- After the code is replaced, the old code is refused.
- A non-member gets 404 for the snapshot and for the stream.
- A player cannot remove another player. The Keeper can.
- A player who calls a Keeper-only route gets 403. A non-member gets 404 for the same route.
- Removing a member detaches their investigators.

**Investigators**

- A draft cannot be attached.
- An investigator the caller does not own cannot be attached.
- An investigator active in another campaign cannot be attached, and can be once it is detached
  there.
- An investigator that was detached from a campaign can be attached to that same campaign again.
- The Keeper can read an attached investigator's full sheet. After it is detached the Keeper
  gets 404 for it.

**Snapshot**

- The join code is present for the Keeper and `null` for a player.
- A player's snapshot has their own sheet and `null` for every other investigator's sheet.
- The snapshot has the same set of fields for every role.

**Stream**

- A message for `everyone` reaches every connected member.
- A message for `keeper` reaches no player.
- A message for one user reaches that user and the Keeper and nobody else.
- A change that fails in the database publishes nothing.
- A member removed while connected receives nothing afterwards.

The hub can be tested with no database and no HTTP: create it, subscribe a few fake members,
publish, and assert what each one received.

---

## 10. Order of work

1. The migration, then create, list and the snapshot for a Keeper alone.
2. The join code: generate, join, replace. Leaving, removing a member, renaming and archiving.
3. Attaching and detaching investigators, and the Keeper's read access to a sheet.
4. The snapshot filter for players.
5. The hub, with its tests, not yet connected to any route.
6. The stream route and the keep-alive.
7. Publishing from the membership and investigator handlers.
8. Connected status.

Steps 1 to 4 give a working room that updates when the page is refreshed. Steps 5 to 8 make it
live.

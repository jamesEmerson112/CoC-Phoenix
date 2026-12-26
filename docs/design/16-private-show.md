# Private Show — Sending to One Phone Only

**Status:** built on 2026-12-25 at the owner's request, on top of the play table slice of
`15-play-table-slice.md`. §6 says what its builder tried. Both pages were then checked in a
browser with the other features of that day, and `15-play-table-slice.md` §10 says what was
seen.

The Keeper can send a picture or a text to one investigator's phone, so that one player sees
something the others do not. Everything that sends to every phone works as before.

---

## 1. On the Keeper's screen

The ON THE PLAYERS' PHONES window has a part called ONE PHONE ONLY, with a row for each
investigator. The row says what that phone privately holds, and CLEAR empties that phone only.

| To send | Drag it onto a row | Or press ONE… and pick a name |
|---|---|---|
| A filled picture slot | Yes | Under the slot, in PICTURES |
| Read-aloud text | Yes | Beside the send button, in NODE |
| A sense line | Yes | At the end of the line, in SENSES |
| Text selected anywhere | Yes | There is no button for this |

- A drop on the rest of the window still sends to every phone. A drop on the heading above the
  rows does nothing, so that a near miss does not show a secret to everyone.
- CLEAR THE PHONES clears the item every phone shows. It leaves the private items alone.
- Emptying a picture slot also clears that picture from any phone that holds it privately.
- A picture dropped on a row of TABLE.DAT is still filed as a portrait.

## 2. On the phone

A private item opens over the sheet like a public one, under the line ONLY YOU CAN SEE THIS. A
phone can hold one public and one private item. When the player has closed neither, the later one
opens first, and closing it opens the other.

FROM THE KEEPER reopens the item that arrived last. The two items are counted apart, so the phone
notes which count rose last. When both are new in the same reply, for example after the phone was
locked, the phone cannot tell their order and treats the private one as the later.

The phone keeps three things in local storage: `phoenix.seenSeq` and `phoenix.seenPrivateSeq`, the
last public and private items the player closed, and `phoenix.arrived`, which item arrived last.
All three are forgotten when the phone changes seats.

## 3. Routes and JSON

| Route | Change |
|---|---|
| `POST /table/campaigns/:id/show` | Takes an optional `investigatorId`. With it, the reply is `{ "investigatorId", "privateShown", "privateShownSeq" }`. Without it, or with null, the item goes to every phone and the reply is unchanged. |
| `GET /table/play/:id` | Adds `privateShown` and `privateShownSeq`, for this investigator only. |
| `GET /table/campaigns/:id` | Adds `privateShown` and `privateShownSeq` to each entry of `investigators`. |

A private item has the shape of a public one, plus `"private": true`:

```json
{ "kind": "picture", "pictureId": "…", "title": "Row C", "slotKind": "location", "private": true }
```

`kind: "clear"` with an `investigatorId` makes `privateShown` null. The sequence number goes up by
one at each private send and each private clear. An investigator who is not in the campaign gives
status 404, and nothing is written.

The feed gets one of three lines: "A picture was shown to Mara Quill only: Row C.", "A text was
sent to Mara Quill only." or "The private item on Mara Quill's phone was cleared."

## 4. Code and data

- `backend/migrations/0006_table_private_show.sql` adds `shown` and `shown_seq` to
  `table_investigators`.
- `private_item` and `private_show_line` in `backend/src/table.rs` are the pure rules.
- `show_to_one` in `backend/src/routes/table.rs` is the one place that writes a private item. The
  public write stays in `show`.

## 5. What keeps it private, and what does not

`GET /table/play/:id` reads the private item from the investigator's own row. The party list, the
join reply and the roll reply do not carry it. The phone's history holds only its own rolls. Only
the Keeper's snapshot reads the feed, and it needs the Keeper's key.

**A player who sets out to look can still get in.** The slice has no accounts. The join reply
lists the investigator id of everyone at the table, and whoever holds an id can open that seat. A
player can do it from the phone's own join screen by picking another investigator. Closing this
needs the accounts of `04-accounts-and-ownership.md`, or a secret for each seat.

## 6. What was tried, and what was not

Tried on 2026-12-25:

- `cargo test`: 214 tests pass, five of them new. Three cover the pure rules. Two are in
  `backend/tests/table_private_show.rs` and drive the real routes against a Postgres database.
- One of those two sends a text and then a picture to one investigator, and searches the whole
  replies of the second phone's play, join and roll routes for the text, the picture's id and its
  name. None is there. The other shows that an investigator of another campaign is refused.
- The same with `curl` against a running server and the example story, with two investigators.
  A request for the campaign without the Keeper's key got status 401.
- `node --check` on both pages' scripts. The phone's choice of item and the Keeper's drop rules
  were also run in Node with a stand-in for the page.

Not tried:

- **Either page in a browser.** The look of the rows, the ONE… buttons and lists, and the private
  item on the phone has not been seen, and no real drag has been made.
- **A real phone.**

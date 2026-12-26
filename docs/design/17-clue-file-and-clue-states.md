# Clue File and Clue States

**Status:** built on 2026-12-25 at the owner's request, on top of `16-private-show.md`. §7 says
what its builder tried. Both pages were then checked in a browser with the other features of
that day, and `15-play-table-slice.md` §10 says what was seen.

Each phone now keeps everything the Keeper has sent to it. The Keeper can also mark each clue of
the story as hidden, hinted or found.

---

## 1. The clue file on the phone

The phone has a fifth tab, CLUES. It lists every text and picture sent to that phone, newest
first, with a title, the time, and a line of the text. An entry sent to that phone alone says
ONLY YOU HAVE SEEN THIS. Tapping an entry opens it as it looked when it arrived.

- The list comes from the server, so it survives a reload and a phone that joins again.
- A clear is not an entry. The same thing sent twice makes two entries.
- An entry that is open stays open while the page redraws. Something the Keeper sends in the
  meantime opens when the player closes the entry.
- A picture's entry stays when its slot is emptied, refilled or removed, and then says that the
  picture is no longer there. A new picture in the same slot does not appear in the old entry,
  because the Keeper never sent it.
- The log starts with this change. Items sent before it are not in any clue file.

On the Keeper's screen, each row under ONE PHONE ONLY shows how many entries that phone's clue
file holds.

## 2. The names of handouts

Every entry has a title made by the server, so the story file has no new line for it. This answers
open question 155 in part, with the limit given below.

1. A picture uses its slot's name.
2. A text uses the title it was sent with.
3. A text sent without a title gets the title of the node the table is in, or "From the Keeper"
   when the campaign has no story.

A title of the third kind is shown in the list only. The text itself opens without it, because it
arrived without it.

The Keeper's buttons and drops send a text without a title. Two passages sent from one node
therefore have the same title in the list, and the line of text under it tells them apart.

## 3. The clue line in a story file

```markdown
- Clue **The Torn Ticket** Dated tomorrow. The ferry has not run for a year.
```

The word `Clue` is followed by the name in bold and then a remark for the Keeper. The line can sit
under a node, between a stage heading and its first node, or before the first node. It is not an
exit, and a link in its remark leads nowhere.

- A clue's id is made from its name by the rule in `03` §1.1. The same name on two lines is the
  same clue in two places. The first remark is the one kept.
- A list item that starts with the word Clue but has no bold name straight after it stays an
  ordinary line and gives a warning. It is not an error, so a story written before this rule is
  still valid.
- The name is what players see when a clue is told to them, so it should not give away the remark.

`backend/content/example_story.md` has three clue lines.

## 4. The CLUES window on the Keeper's screen

The window lists the clues of the current node, then the others of the current stage, then the
rest. Each row has the name, the place, the remark, and the buttons HIDDEN, HINTED and FOUND with
the current one inverted. The title bar counts the found ones, such as CLUES 3/11. A change writes
a line in the feed.

A found clue has a TELL button. It sends the clue's name, and nothing else, to every phone as a
text, so the name also lands in the clue files. The remark is never sent.

Importing a story again keeps the state of every clue it still names and adds new ones as hidden.
A clue the story no longer names leaves the list. Its state is kept in the database and comes back
if the story names it again. A renamed clue is a new clue.

## 5. Routes and JSON

| Route | Change |
|---|---|
| `PUT /table/campaigns/:id/clues/:slug` | New, for the Keeper. Takes `{ "state": "hidden" }`, `"hinted"` or `"found"`. The reply is `{ "slug", "name", "state" }`. Another word gives status 400, and a clue the story does not name gives 404. |
| `GET /table/campaigns/:id` | Adds `clues`, and `handoutCount` to each entry of `investigators`. |
| `GET /table/play/:id` | Adds `handouts`, for this investigator only. |
| `PUT /table/campaigns/:id/story` | The reply adds `clues`, the number of clues in the story. |
| `POST /table/campaigns/:id/show` | The request and the reply are unchanged. A text or a picture is also logged. |

An entry of `clues` has `slug`, `name`, `remark`, `nodeIds`, `stageIds`, `state` and `changedAt`,
which is null until the state first changes. The compiled story also has a `clues` list on the
story, on each stage and on each node.

An entry of `handouts` has `id`, `kind`, `title`, `named`, `private` and `at`. `named` is false for
a title the server took from the node. A text also has `text`. A picture also has `slotKind`,
`pictureId` and `gone`. `pictureId` is null when `gone` is true.

## 6. Code, data and privacy

- `backend/migrations/0007_table_clues.sql` adds `table_handouts` and `table_clues`.
- `backend/src/routes/clues.rs` holds the log, the lists and the clue route.
- `Clue`, `CluePlaces` and `Graph::clue_places` in `backend/src/scenario.rs` are the parser's part.
  `handout_title` in `backend/src/table.rs` makes the titles.

One SQL condition, `MAY_SEE` in `clues.rs`, decides which entries an investigator may see. The
phone's list and the Keeper's count both use it. Removing an investigator removes their private
entries, so none can turn into an entry for everyone.

The limits of `16-private-show.md` §5 still hold: whoever opens another investigator's seat sees
that seat's clue file. There is one more. A picture's address needs no key, and it stays the same
when the slot is refilled. A phone that was once sent a slot's picture knows that address. If the
Keeper puts a different picture in the same slot and sends it to one phone only, another player
could still open it at the old address, and a phone that still shows the old picture would load
the new one. Use a new slot for a private picture.

## 7. What was tried, and what was not

Tried on 2026-12-25 and 2026-12-26:

- `cargo test`: 222 tests pass, eight of them new. Four are in
  `backend/tests/table_clue_file.rs` and drive the real routes against a Postgres database.
- One of those sends a titled text and a picture to the first phone only. It then searches the
  whole replies of the second phone's play, roll, join, seat, character and content routes, and
  the phone page, for the text, the title, the picture's id and name, and the entries' ids. None
  is there.
- The same with `curl` against a running server and a small story, with two investigators, clue
  states, and a second import that kept them.
- `node --check` on both scripts. Their drawing functions were also run in Node on the server's
  real replies, with a stand-in for the page. Real taps and clicks were not part of that.

Not tried: either page in a browser, a real phone, and how the five tabs look on a narrow screen.

## 8. Choices for the owner to confirm

1. **A late investigator sees only what was sent after they joined.** An item that was still on
   the phones when they joined opens on their phone but is not in their clue file. The other
   choice is to show everything that was sent to everyone.
2. **A node's title can reach the players.** It becomes the title of a text sent without one. A
   title such as "The Guard Is Lying" would give something away. The other choices are a neutral
   title, or a way to name a read-aloud passage in the story file, which would also tell two
   passages of one node apart.
3. **A refilled slot leaves its old entries without a picture.** This also happens when the Keeper
   only replaces a bad copy of the same picture. Sending it again makes a new entry.
4. **TELL can be pressed again**, and each press makes another entry.

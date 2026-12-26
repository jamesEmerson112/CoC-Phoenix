# Play Table Slice — Running It and Filling a Campaign In

**Status:** built on 2026-12-24 at the owner's request. It runs. It is a first slice and not the
design of `04` to `07` carried out in full. §8 lists the differences. Five features were added
on 2026-12-25. §10 lists them with the spec that covers each.

This page says how to start the play table, what the two screens do, and how a story, its
pictures and its sounds get into the database. It also says what was tried and what was not.

---

## 1. What the slice is

One computer runs the server and a Postgres database. The Keeper opens the Keeper's screen in a
browser on that computer. Each player opens the phone view in the browser of a phone on the same
local network. Nothing is hosted on the internet.

The slice holds five things:

- a **campaign** with a six-character join code
- a **story**, written in the format of `03-scenario-format.md`, shown to the Keeper as a map of
  branches with the table's current place marked
- the **investigators** at the table, each a finished character from the signup wizard, with
  hit points, Sanity, Luck and magic points that the Keeper changes during play
- **picture slots** for characters, locations and items, which start empty and take a pasted
  picture
- **music and sound slots**, which start empty and take a link, such as a YouTube link

---

## 2. Starting it

Docker and Rust are needed, as for the signup backend.

```bash
cd backend
KEEPER_KEY=choose-a-key bash tools/run-table.sh
```

The script starts Postgres, waits for it, and runs the server on port 8080 for the whole local
network. The server prints the two addresses when it is up: the Keeper's, with the key in it, and
the one for the phones.

The Keeper opens `http://localhost:8080/keeper?key=choose-a-key` on the computer that runs the
server. The key leaves the address bar at once and is kept for that browser tab. The Keeper's
screen shows the address for the phones in its menu bar, for example
`http://192.168.1.20:8080/play`, with the join code beside it. When the server was started for
this computer only, with `BIND_ADDR=127.0.0.1:8080`, the menu bar says that phones cannot connect
in place of the address.

Four things to know:

- **The firewall has to let the phones in.** The first run that listens on the local network
  makes Windows or macOS ask whether to allow incoming connections. Allow it. Phones cannot
  connect until it is allowed. On the Windows computer this was built on, a rule that allows
  `backend\target\debug\coc-phoenix-backend.exe` already exists for the network it is on, so
  no prompt is expected there. A release build is a different program file and would be asked
  about separately.
- **Without `KEEPER_KEY` the key changes at every start.** The server then prints a new random
  key each time, and an open Keeper's screen asks for it again.
- **Plain `cargo run` listens on this computer only.** `BIND_ADDR` is `127.0.0.1:8080` when
  unset. That is right for working alone. The script sets `0.0.0.0:8080`.
- **This is for a home network.** The signup routes have no sign-in at all, and the phone view
  trusts whoever holds an investigator's address. Do not forward the port to the internet.

The first start against a database made before 2026-12-24 adds five tables, all named
`table_…`. It changes no existing table. The project's own `coc_phoenix` database has had this
done.

Two rules about the migration files follow from how sqlx works. It stores a checksum of each
file's bytes when it applies it, and refuses to start if a file it has applied has changed.

- **`0004_table_slice.sql` and `0005_table_notes.sql` are frozen**, like the three before them.
  A change to the tables goes in a new file, `0006_…`.
- **The files must keep Unix line endings.** A checkout on Windows that turns them into Windows
  line endings changes their bytes and stops the server with "migration 1 was previously applied
  but has been modified". The line `backend/migrations/*.sql text eol=lf` in `.gitattributes`
  prevents that. It was added on 2026-12-24, after exactly this happened.

---

## 3. The Keeper's screen

`/keeper` is a desktop of windows in Style A.

![The Keeper's screen with the example story, with the NOTES window folded](img/15-keeper-screen.png)

| Window | What it does |
|---|---|
| STORY.MAP | One stage of the story as a diagram, with that stage's nodes as a list under it. A tab for each stage chooses the stage. The map shows the stage the table is in until another tab is clicked, and it goes back to following the table when a node or an action is clicked. The current node is inverted, and a node that can be reached from it has a thick outline. Clicking a node moves the table there. §3.1 says how a stage is drawn. |
| NODE | The current node: read-aloud text with a button that sends it to every phone, the actions the investigators can take, the Keeper's notes, Sanity checks, and rolls with their results. Clicking an action or a linked roll result moves the table to that node. |
| SENSES | The stage the table is in, described through the five senses: what the investigators see, hear, smell, feel and taste. It changes when the table moves into another stage. A line marked HERE belongs to the current node only. A sense the story has not written shows as an empty placeholder. Nothing in this window reaches the phones unless a line is dragged onto ON THE PLAYERS' PHONES. |
| TABLE.DAT | One row for each investigator, with − and + under hit points, Sanity, Luck and magic points. The step is 1, 5 or 10. A row is dim while that phone is not connected. |
| PICTURES | The picture slots. The slots the current node names come first. §5.2 says how to fill one. SHOW puts a filled picture on every phone. CLEAR empties a slot on the second click. Emptying the slot whose picture is on the phones clears the phones as well. A slot's picture is loaded when the slot is scrolled near, so a campaign with many pictures opens quickly. |
| SOUND | The music and sound slots, each with a field for a link. A web address typed without `https://` in front, such as `youtu.be/…`, is completed. PLAY plays it on the Keeper's computer. Music and ambience loop and a sound effect plays once, and one of each can play together. STOP and each channel's volume are in the WHAT IS PLAYING window at the top of the right column. `18-scene-and-ambience.md` covers the three channels. |
| NOTES | Links, text and pictures kept for later. They belong to no campaign, so every campaign shows the same notes. Type a title, a link or some text and press KEEP THIS NOTE. Pasting a link or some text anywhere outside a field makes a new note. A pasted picture goes into the selected slot or note, and makes a new note when nothing is selected. A picture can be added to a note with its button, by pasting while the note is selected, or by dropping a file on it. DELETE asks for a second click. |
| ON THE PLAYERS' PHONES | What the phones are showing now, with a button that clears it. A picture is shown small above its name. A filled picture slot, read-aloud text or a sense line dragged onto this window is shown on the phones. |
| FEED.LOG | What has happened: joins, rolls, changes to the numbers, node moves. |
| CLUES | The story's clues, each marked hidden, hinted or found. `17-clue-file-and-clue-states.md` covers it. |
| CLOCK | The campaign's day and time, with the timed events that are coming or due. `19-game-clock-and-action-timeline.md` covers it. |
| TIMELINE | The action timeline of an encounter, which takes the place of rounds. `19-game-clock-and-action-timeline.md` §3 covers it. |

The menu bar has four buttons. JOIN QR shows a code that a phone's camera reads to open the
phone view with the join code filled in (`20-join-by-qr.md`). WHAT IS MISSING lists every
empty slot and every thin node.
STORY FILE opens the story's text for editing and import. CAMPAIGNS goes back to the list, where
a campaign is created, with the example story if wanted.

The story file editor does not throw text away on one click. LOAD THE EXAMPLE over text that is
already there, and CLOSE with text that has not been imported, each ask for a second click.
Escape closes the other panels and leaves the editor open. If the server starts again with a
new key while a panel is open, the key prompt is drawn above the panel, so the key can be typed
without closing the editor.

The screen has three columns. Until a window is moved, the left one holds NODE, CLUES and
PICTURES. The middle one, the widest, holds STORY.MAP, TABLE.DAT, TIMELINE and NOTES. The right
one holds whatever is playing, then CLOCK, ON THE PLAYERS' PHONES, SENSES, SOUND and FEED.LOG.
A browser that saved its window places before 2026-12-25 keeps them, and each new window is
added at the end of its column. On a screen wider than 1100
pixels each column scrolls on its own, and the menu bar and the bar at the bottom stay in place.
A narrower screen has two columns, and one under 720 pixels has a single column, and there the
whole page scrolls.
Moving the table to another node puts the left column back at its top, and on a narrower
screen the page, so the new node's read-aloud text is in view.

Clicking a window's title bar folds the window down to that bar, and clicking it again opens it.
The browser remembers which windows are folded.

Dragging a window by its title bar moves it. While it is dragged, each column shows a dashed
outline, and a box that says MOVE HERE shows where the window would land: above the window under
the pointer, or at the end of a column. The browser remembers the places, so another computer
keeps its own. Once a window has moved, the bar at the bottom has a RESET THE WINDOWS button that
puts every window back as the paragraph above describes. The window that holds whatever is
playing stays at the top of the right column. §3.2 lists what else can be dragged.

The screen asks the server for the campaign's state every two seconds. When the server does not
answer, the bar at the bottom says so until it answers again. Any other message in that bar
goes away after ten seconds. A window that is redrawn keeps the text being typed in it and how
far its lists are scrolled.

Pressing Enter in a one-line field does what the button beside it does: it saves a sound slot's
link, adds a slot, keeps a note, or creates a campaign once a name is typed. A new slot's name
needs at least one letter or digit.

A link inside a note opens without selecting the note. Text pasted into a field goes into the
field, even when the clipboard also holds a picture of that text.

A long word or a long web address breaks across lines inside its window. A campaign name or a
message too long for its bar is cut short with three dots, and the whole text shows when the
pointer rests on it, so the buttons of the menu bar stay on the screen.

### 3.1 How a stage is drawn

A stage is drawn around its hub, the node that the most other nodes of the stage lead to. The
nodes written before the hub sit in rows above it. The nodes written after it sit in at most
five columns under it, and a new column starts at each node the hub leads to. Nothing in the
story file has to say which node is the hub.

- A bright line joins a node to the next scene. A faint arrow is any other link. A dashed line
  is a roll result.
- A filled corner on a box means the node leads back to the hub. A hollow corner means it leads
  to the node after the hub that the most nodes lead to, which is usually the way out of the
  stage. These two links are drawn as marks because their lines would cover the map.
- A link that leaves the stage ends at a dashed box. Clicking the box opens the other stage's
  map. It does not move the table.

A story in which no stage has eight nodes and a node that five others lead to is drawn whole, in
rows by distance from the start, with no tabs. In that drawing a solid line is an action, a
dashed line is a roll result, and a faint line leads back to an earlier node. A diagram wider
than the window scrolls sideways and keeps the current node in view.

---

### 3.2 Dragging and dropping

Every button still does what it did. Dragging is a second way to do the same things. The place a
drop would land on shows a dashed outline while the pointer is over it.

| Drag this | Onto this | What happens |
|---|---|---|
| A filled picture slot | ON THE PLAYERS' PHONES | The picture is shown on every phone, as SHOW does. |
| Read-aloud text or a sense line | ON THE PLAYERS' PHONES | The text is sent to every phone. |
| Text selected anywhere, in this page or in another program | ON THE PLAYERS' PHONES | The text is sent to every phone. |
| A filled picture slot, or a note's picture | Another picture slot | The picture is copied into that slot. The first one keeps its picture. |
| A picture file, a filled slot, or a note's picture | An investigator's row in TABLE.DAT | The picture is filed as that investigator's portrait. |
| A picture file | A picture slot or a note | The picture is filed there. |
| A picture file, a link or some text | The NOTES window | It is kept as a new note. |
| A link | A sound slot | The link is saved, as SAVE does. |

A drop on a slot or a note that already has a picture does not replace it at once. The bar at the
bottom asks for the drop again, and a second drop on the same place within ten seconds replaces
the picture. A note's picture cannot be dropped on the phones window, because the server shows
slot pictures only: drop it on a slot first. A link or text dropped on a field goes into the
field, as in any page. A file or a link dropped anywhere else is refused with a message, so the
browser does not leave the page to open it.

The windows are not redrawn while something from the page is being dragged, because redrawing
the thing being dragged would end the drag. What the server sent in the meantime is drawn when
the drag ends. The nodes of the story map cannot be dragged, since a click on one moves the
table. Dragging works with a mouse or a trackpad, not on a touch screen, so the phone view has
none of it.

## 4. The player's phone

`/play` first asks for the join code. It then lists the finished investigators and lets the
player pick one. A player with no investigator can make a quick one there: a name, pronouns and a
career, with the server rolling the dice and choosing four hobbies. The full wizard in
`prototype/` is the proper way to make one.

The phone remembers its investigator, so reopening the page returns to the sheet.

![The phone view: the sheet, the roll sheet, and a picture sent by the Keeper](img/15-phone-view.png)

The sheet follows the "Style A desktop · full investigator record" board, with its windows
stacked in one column. A strip with hit points, Sanity, Luck and magic points stays at the top,
and a number that the Keeper has just changed shows the change for a few seconds. Five tabs sit
at the bottom: SHEET, SKILLS, HISTORY, CLUES and PARTY. CLUES is the clue file, which keeps
everything the Keeper has sent to that phone (`17-clue-file-and-clue-states.md`). The day and
the time show under the strip, and during an encounter the next actors do too.

Tapping a characteristic, a skill, the Sanity roll button or the Luck roll button opens the roll
sheet. The player picks regular, hard or extreme, then types what their own dice show, or lets
the server roll. The server looks the value up on the frozen sheet and grades the roll by the
rules in `docs/context/11-dice-and-skill-rolls.md`. The result goes to the Keeper's feed.

When the Keeper sends read-aloud text or shows a picture, it opens over the sheet. After it is
closed, a FROM THE KEEPER button in the top line opens it again.

A phone never receives the story, the Keeper's notes or another player's sheet. Two parts of
the story can reach it since 2026-12-25: the name of a clue the Keeper tells, and the title of
the current node, which becomes the title of a text sent without one.

---

## 5. Filling a campaign in

The Keeper does not have to do this by hand. The intended way is to hand the material to Claude
in a session in this repository and let it do the filing. Each part below gives both ways.

### 5.1 The story

**With Claude.** Paste the story into the chat and say which campaign it is for. Claude writes
it as a story file, imports it, fixes whatever the compiler reports, and then reads the list of
gaps back.

A story file made from a published scenario goes in `backend/private/stories/`, which git
ignores. It must never be committed. The database is yours and may hold it. A story of your own
can live anywhere.

A long story can arrive one stage at a time. An import replaces the whole story, so a campaign
has one story file. A later stage is added to the end of that file under its own `# Stage N:`
heading, and the file is imported again. Node ids must stay different across stages, and the
last node of one stage gets an exit to the first node of the next. Each stage's environment is
written as five sense lines under its heading, taken from the story's own descriptions. `03`
§1.7 has the lines. The SENSES window on the Keeper's screen shows them.

**By hand.** Press STORY FILE on the Keeper's screen, paste or type the story in the format, and
press IMPORT. Errors are listed with their line numbers and nothing is saved until there are
none. From a terminal the same thing is:

```bash
export KEEPER_KEY=choose-a-key
bash tools/table.sh campaigns
bash tools/table.sh story <campaign-id> private/stories/my-story.md
```

Importing again is safe. It replaces the story, keeps every slot and whatever is in it, and adds
slots for new props. It never removes a slot. If the node the table was on no longer exists, the
table goes back to the start.

The format is in `03-scenario-format.md`. The lines that make slots are in its §1.6:

```markdown
- Character **The Night Guard** Bored, lonely, and afraid of losing the job.
- Location **Row C** A long row of orange roller doors.
- Item **The Ledger**
- Music **Low Drone** https://www.youtube.com/watch?v=XXXXXXXXXXX
- Sound **Chain Rattle**
```

`backend/content/example_story.md` is a complete invented story that uses every kind of line.

`backend/content/kashima-phase-1.md` is the owner's own story, The Kashima Experiment, in three
stages and 111 nodes. On a new computer, `bash tools/table.sh load "The Kashima Experiment"
content/kashima-phase-1.md` makes a campaign and imports it in one step.

`backend/content/example_notes_carrow_rock.txt` and `example_story_carrow_rock.md` are a worked
conversion, also invented: a page of rough notes of the sort a Keeper might paste, and the story
file made from it. The notes asked for four things the format cannot say yet. `03` §6 lists them,
and they are open questions 152 to 155.

### 5.2 Pictures

A picture slot has a kind (character, location or item) and a name. The story makes the slots,
so a pasted picture only has to be put in the right one.

**On the Keeper's screen.** Click a slot, then press Ctrl+V, or Cmd+V on a Mac, with a picture
on the clipboard. A file can also be dropped on a slot, or chosen with the slot's FILE button.
A drop on a slot that already has a picture asks for the drop a second time. §3.2 lists the
other things that can be dropped on a slot.
Once a picture is filed the slot is no longer selected, so a second paste does not replace it.
Clicking a selected slot again also clears the selection.
ADD A SLOT at the bottom of the window makes a slot the story does not name.

**With Claude.** Save the pictures into a folder, such as `backend/private/pictures/my-story/`,
and tell Claude where they are. Claude looks at each picture, decides whether it is a character,
a location or an item and which slot it belongs to, and files it:

```bash
bash tools/table.sh picture <campaign-id> location "Row C" private/pictures/my-story/row-c.png
```

A picture pasted straight into a chat with Claude can be seen by Claude but is not a file on the
disk, so it cannot be filed from there. Save it into the folder first.

Each investigator who joins gets a character slot under their own name. A picture filed there
is the portrait on that player's phone.

Pictures are stored in the database, in `table_pictures`, up to 16 MB each.

### 5.3 Music and sound

A sound slot has a kind (music, ambience or sound) and a name, and holds one link. Paste the link into
the slot's field on the Keeper's screen and press SAVE, or:

```bash
bash tools/table.sh sound <campaign-id> music "Low Drone" "https://www.youtube.com/watch?v=XXXXXXXXXXX"
```

A YouTube link plays in YouTube's own embedded player on the Keeper's computer, after the
Keeper presses PLAY. Any other link is played as an audio file. Nothing is downloaded or stored
except the link. If a video refuses to play embedded, the window has a link that opens it in a
new tab.

Sound plays on the Keeper's computer only, through whatever speakers it has. The phones play
nothing.

### 5.4 Notes

The NOTES window is the place for anything that is not sorted yet: a link to read later, a
picture with no slot, a line of an idea. From a terminal:

```bash
bash tools/table.sh note "A title" "https://example.org/a-page" "Why it was kept."
bash tools/table.sh notes
bash tools/table.sh note-picture <note-id> some-picture.png
```

A note that points at someone else's page keeps the link and a line in our own words. It does
not copy the page. A note's picture is stored in the database only.

### 5.5 What is still missing

```bash
bash tools/table.sh gaps <campaign-id>
```

This prints every picture slot without a file, every sound slot without a link, every stage
with a sense not written, every node without read-aloud text, every node without Keeper notes,
and the compiler's warnings. The
WHAT IS MISSING button on the Keeper's screen shows the same list. It is the checklist to work
down, and the list Claude reads back after an import.

---

## 6. Where the code and the data are

| Place | What is there |
|---|---|
| `backend/src/scenario.rs` | The story compiler. Pure: text in, graph and diagnostics out. |
| `backend/src/table.rs` | Join codes, roll grading, clamping the four numbers, the gaps report. Pure. |
| `backend/src/routes/table.rs` | Every route under `/table`. |
| `backend/src/routes/pages.rs` | Serves the two screens and their files. |
| `backend/web/` | `keeper.html`, `keeper.js`, `play.html`, `play.js`, `style-a.css`. Plain files, no build step. The server reads them from disk at each request, so an edit shows on reload. |
| `backend/content/example_story.md` | The invented example story. The Keeper's screen can load it into a new campaign. |
| `backend/content/example_notes_carrow_rock.txt`, `example_story_carrow_rock.md` | Rough notes for a second invented story, and the story file made from them. |
| `backend/migrations/0004_table_slice.sql` | The five tables. |
| `backend/migrations/0005_table_notes.sql` | The notes table. |
| `backend/migrations/0006` to `0009` | The private item on an investigator's row, the handouts and clues tables, the ambience kind, and the clock and encounter tables. |
| `backend/src/clock.rs`, `backend/src/routes/clock.rs` | The game clock and the action timeline: the pure rules, then the routes. |
| `backend/src/routes/clues.rs` | The clue states and the clue file. |
| `backend/src/join_qr.rs` | The join address and its QR code. Pure. |
| `backend/tools/` | `run-table.sh` and `table.sh`. |
| `backend/private/` | Ignored by git. For stories and pictures that must not be committed. |

The tables are `table_campaigns`, `table_investigators`, `table_pictures`, `table_sounds`,
`table_feed` and `table_notes`, and since 2026-12-25 also `table_handouts`, `table_clues`,
`table_clocks`, `table_timed_events_done`, `table_encounters` and `table_encounter_actors`. Stages and senses need no table of their own, because they are
part of the compiled story that `table_campaigns` already stores. The prefix keeps them clear of the table names that `04` to `10` reserve.

---

## 7. Routes

Keeper routes need the header `x-keeper-key`.

| Route | What it does |
|---|---|
| `GET /table/campaigns`, `POST /table/campaigns` | List the campaigns. Create one from `{ "name": … }`. |
| `GET /table/campaigns/:id` | Everything the Keeper's screen shows. |
| `GET /table/campaigns/:id/story`, `PUT …/story` | Read the story's text. Import a story, sent as the request body. |
| `GET /table/campaigns/:id/gaps` | The list of what is missing, as plain text. |
| `POST /table/campaigns/:id/node` | Move the table to `{ "nodeId": … }`. With `via`, the move is by an action, and the action's time cost is added to the clock. |
| `POST /table/campaigns/:id/show` | Show text or a picture on the phones, or clear them. With `investigatorId`, on that phone only (`16-private-show.md` §3). |
| `PUT /table/campaigns/:id/clues/:slug` | Set a clue to hidden, hinted or found (`17` §5). |
| `GET /table/campaigns/:id/join-qr` | The join code as an SVG picture (`20`). |
| `PUT /table/campaigns/:id/clock`, `POST …/clock/advance`, `PUT …/clock/settings`, `POST …/clock/events` | Set the clock, move it on, change its settings, and mark a timed event done or not (`19` §5). |
| `POST /table/campaigns/:id/encounter`, `DELETE …`, and the routes under `…/encounter/` | Start and end an encounter, run and pause its clock, and add, change and remove actors (`19` §5). |
| `PUT /table/campaigns/:id/pictures/:kind/:slug/file`, `DELETE …` | Fill a picture slot with the request body, making the slot if needed. Empty a slot. |
| `PUT /table/campaigns/:id/sounds/:kind/:slug` | Make a sound slot, or set its name, note or link. |
| `POST /table/investigators/:id/adjust` | Change hit points, Sanity, Luck or magic points by a delta. |
| `GET /table/notes`, `POST /table/notes` | List the Keeper's notes. Keep one from `{ "title": …, "url": …, "body": … }`. |
| `DELETE /table/notes/:id` | Remove a note and its picture. |
| `PUT /table/notes/:id/picture` | Put a picture, sent as the request body, into a note. |

Player routes need no key.

| Route | What it does |
|---|---|
| `GET /table/join/:code`, `POST /table/join/:code` | See a campaign's investigators. Seat a finished character. |
| `GET /table/play/:id` | Everything one phone shows. |
| `POST /table/play/:id/rolls` | Record a roll and get its grade. |
| `GET /table/pictures/:id/file` | A picture's bytes. |
| `GET /table/notes/:id/picture` | A note's picture. An image element cannot send the key, so the note's random id is the only guard. |

---

## 8. How the slice differs from the specs

The slice was built to be used soon. The specs describe the fuller design. Where they differ,
the specs still stand as the plan.

- **No accounts.** `04` gives every player an account or a guest identity. The slice has none.
  A phone holds an investigator's id and that is all. The Keeper is whoever has the key.
- **Polling, not a live stream.** `05` sends changes to phones as they happen. The slice has each
  screen ask every two seconds.
- **Direct changes, no history.** `06` records every change to hit points and Sanity as an event
  that can be undone. The slice changes the number and writes a line to the feed.
- **Rolls are graded and logged only.** `07` covers spending Luck, pushing a roll, bonus and
  penalty dice, and marking a skill for improvement. The slice does none of these.
- **No Sanity rules.** `08` covers temporary and indefinite insanity. The slice lets the Keeper
  lower Sanity by hand.
- **The story's rolls are not sent to phones.** The Keeper sees a node's rolls and asks for them
  aloud. The players roll from their own sheets.
- **Nothing from `09`, `10` or `11`.**
- **The action timeline is a house rule.** The published rules order a fight by rounds. The
  owner's rule has no rounds: each actor has a speed and acts once every K / speed seconds on
  the encounter's clock, so a fast actor acts several times while a slow one acts once.
  `19-game-clock-and-action-timeline.md` §3 and §6 give the rule and its defaults.

---

## 9. What was tried, and what was not

Tried on 2026-12-24, on Windows, with the server and both screens on one computer:

- `cargo test`: 209 tests pass. That is the 177 from signup, 24 for the story compiler, and 8 for
  the table's pure rules. The four database tests ran against a real Postgres.
- Stages, senses and notes, in a browser at desktop size: the SENSES window followed the table
  across the three stages of the example story, showed a node's own line marked HERE, and said
  so when a node was under no stage. A story of 37 nodes in one stage imported with no warnings
  and its diagram scrolled sideways. A link and a picture were kept as notes from the terminal,
  and a pasted link and a pasted picture became notes through scripted paste events. The phone's
  data was read and holds no senses and no notes.
- `cargo clippy --all-targets`: the only warnings in the slice's files are about the layout of
  list items in doc comments, which follows the owner's comment protocol.
- The example story imports as 9 nodes, 8 picture slots and 7 sound slots, and its diagram
  matches the one in `03` §3.
- In a browser at desktop size: creating and opening a campaign, moving between nodes, sending
  read-aloud text, filing a picture into a slot, the refusal of a picture over 16 MB and of a
  file that is not a picture, showing a picture, changing the numbers, saving a
  YouTube link and playing it, and the list of what is missing.
- In the same browser at phone size: joining by code, making a quick investigator, the sheet,
  the skills tab, a typed roll and a server roll, the picture sent by the Keeper, and the
  portrait.
- `tools/table.sh`: creating a campaign, importing a story, filing a picture, setting a link,
  adding a slot, the gaps report, and the refusal of a request with no key.
- Two phone views at one table in two browser tabs: each saw the other in the party list as
  connected, a change made by the Keeper showed on the phone with its badge, and read-aloud text
  opened on the phone.
- The second story, from rough notes to a running campaign, with `tools/table.sh` alone.
- `tools/run-table.sh`, against the project's own database, listening on this computer only.

Tried on 2026-12-25, after the Keeper's screen was rearranged into three columns with a map for
each stage, on Windows, with the server listening on this computer only:

- `cargo test`: 209 tests pass. No Rust file changed that day.
- The Kashima story: the map of each of its three stages, and every window drawn at each of its
  111 nodes, with the table itself left where it was.
- 4,200 generated stories, with stages of 1 to 60 nodes, a hub first, last or absent, nodes under
  no stage, and links across stages, to missing nodes and to the node itself: every one drew
  with one box for each node, no box over another and none outside the drawing.
- A story whose every text carried HTML: none of it reached the page as markup.
- A story, slots, notes and a campaign name made of 180-letter words and 220-letter addresses,
  at 1280, 1000 and 700 pixels wide: no window grew wider than its column, and the menu bar kept
  its buttons.
- A campaign with no story, and a story with no nodes: every window drew.
- 1,500 requests for the campaign in a row: the page's element count did not change and its
  memory did not grow.
- On the example campaign, with a phone-sized tab beside the Keeper's: a phone connecting, a
  change to hit points, read-aloud text, a picture shown and then emptied from its slot, the two
  clicks that empty a slot and delete a note, the story file editor's second click, a refused
  key with a panel open, a link typed without `https://`, Enter in the fields, and the screen at
  1110, 1000 and 700 pixels wide.
- Dragging, with the mouse driven for real in the browser, on the example campaign: a window
  moved into another column, to the top of a column, to the end of one and into an empty one,
  at 1292 and at 700 pixels wide; a click on a title bar still folding the window; RESET THE
  WINDOWS; a filled slot onto the phones window; read-aloud text onto the phones window; a slot
  onto an empty slot; a slot onto a filled slot, which asked for the second drop and replaced
  the picture on it; a note's picture onto a slot and onto the phones window, which refused it;
  and a slot onto an investigator's row.
- Dragging, with scripted events standing in for another program: a link and a bare
  `youtu.be/…` address onto a sound slot, plain text onto a sound slot, which refused it; a
  link, text and a picture file onto the NOTES window; a picture file onto an investigator's
  row, onto a filled slot and onto a note with a picture; a file and a link dropped on no
  target; and a link over a field, which was left to the field.
- A window's places after a reload, places saved in a broken or outdated form, a window that is
  not redrawn while something is dragged, and a drag that never ended being cleared by the next
  press of the mouse.

Not tried:

- **Enter in the new picture slot's name.** It opens the file chooser, which a script cannot
  drive.
- **A real phone.** The phone view was only seen in a desktop browser set to a phone's size.
- **A second device on the network.** The server was started on the local network address, and
  the phone view was loaded from `http://192.168.1.20:8080/play` in a browser on the same
  computer: joining by code, a quick investigator, a typed roll, and a picture sent by the
  Keeper all worked from that address. No phone or second computer has connected to it.
- **A real paste, a real drop, and the file chooser.** The three ways of filing a picture were
  driven by scripted events in the browser, and all three filed the picture. Nobody has pressed
  Ctrl+V with a copied picture, dragged a file from a folder, or picked one in the chooser.
- **A drag from another program.** Nobody has dragged a link from the address bar, text from
  another window, or a picture from a web page onto the Keeper's screen. Those drops were
  scripted. Drags that begin and end inside the page were done with the mouse.
- **Dragging in Safari or Firefox.** Every drag was tried in one Chromium browser.
- **A Mac.** Nothing in the slice is specific to Windows, but it was not run on one.
- **YouTube from the network address.** Playback worked from `localhost` and from `127.0.0.1`.
  The Keeper's screen should be opened at `localhost`, as the server's printed address says.
  Whether a YouTube Premium account removes advertisements inside an embedded player depends on
  being signed in to YouTube in that browser, and was not tried.
- **The font offline.** The screens ask Google Fonts for DotGothic16 and fall back to the
  device's monospace font when there is no internet. The font file is not bundled.
- **Several phones at once.**

---

## 10. Added on 2026-12-25

The owner picked five features from a list of suggestions, and coding agents built them, each
on its own branch. Each has its own spec, and each spec ends with the choices the owner has not
confirmed.

| Feature | Spec | Migration |
|---|---|---|
| Sending a picture or a text to one phone only | `16-private-show.md` | `0006` |
| The clue file on the phone, and clue states for the Keeper | `17-clue-file-and-clue-states.md` | `0007` |
| SET THE SCENE, and a third sound channel for ambience | `18-scene-and-ambience.md` | `0008` |
| The game clock, timed events, time costs and the action timeline | `19-game-clock-and-action-timeline.md` | `0009` |
| Joining by QR code | `20-join-by-qr.md` | none |

A server that was running before these features must be started again, and the start applies
the four migrations. They were applied to a copy of the owner's database on 2026-12-26: every
row count was unchanged, and both campaigns and both phone views opened.

Tried on 2026-12-25 and 2026-12-26 with the five features merged, on Windows, with the server
listening on this computer only:

- `cargo test`: 254 tests pass on a new database with the nine migrations applied in order.
  `cargo check --all-targets` is clean, and `node --check` passes on every file in
  `backend/web/`. The database tests remove the campaigns and characters they make.
- In a browser at 1720 pixels wide, with two phone-sized tabs beside it, on an invented story:
  - SET THE SCENE started the music and the ambience and sent the location picture. The
    volume controls changed one channel at a time and kept their places through a redraw, and
    STOP faded a channel out.
  - ONE… sent read-aloud text to one phone, and a slot dragged onto a name sent its picture
    to that phone. The other phone's data did not hold either.
  - A clue marked FOUND and then told reached both phones. The CLUES tab listed what each
    phone had been sent, and an entry opened again on a tap.
  - An action with a time cost moved the table and the clock together. A timed event came due
    at its time, and its button moved the table to its node.
  - In an encounter, an added actor with speed 150 acted three times before an investigator
    with Dexterity 50 acted once. The phones showed that actor as `???`, and their data held
    neither its name nor its speed. The due investigator's phone showed YOUR ACTION.
  - The JOIN QR panel said that phones cannot connect, and a phone tab opened with `?code=`
    filled the code in. A QR decoder read the served code as the join address.

Not tried with these features:

- **A real phone, a phone's camera, or a second device.** The QR code was read by a decoder
  on the same computer, from a server that listens on this computer only.
- **AUTO**, the switch that sets the scene at every move.
- **A link to an audio file.** Both test links were YouTube videos.
- **The effects channel**, **SLOW ACTION**, **DELAY**, and changing an actor's speed, in the
  browser. The database tests cover the last three.
- **A long fight left running.** RUN was watched for a few seconds at a time.

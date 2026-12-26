# Setting the Scene, and the Ambience Channel

**Status:** built on 2026-12-25 at the owner's request, on top of `15-play-table-slice.md`. §5 says
what was checked and what was not.

---

## 1. The story line

```markdown
- Ambience **Name** optional remark and link
```

The line follows every rule of the `Music` and `Sound` lines in `03-scenario-format.md` §1.6. It
can stand before the first node, under a stage or in a node. Importing the story makes one empty
sound slot for it, of the kind `ambience`. A list item that starts with the word `Ambience` and has
no name in bold is an error, as it is for the other prop words. Such a line was a Keeper note
before this change.

`backend/migrations/0008_table_ambience.sql` lets `table_sounds` hold the new kind. The route
`PUT /table/campaigns/:id/sounds/:kind/:slug` and the `sound` command of `tools/table.sh` take
`ambience` as a kind. WHAT IS MISSING lists an ambience slot without a link.

## 2. Three channels

| Channel | Slot kind | Plays |
|---|---|---|
| MUSIC | `music` | In a loop |
| AMBIENCE | `ambience` | In a loop, under the music |
| EFFECTS | `sound` | Once, and then the channel is empty again |

The three play together on the Keeper's computer. Starting a cue replaces what its own channel was
playing and leaves the other two alone. The old cue fades out over one second while the new one
starts. STOP fades out in the same way.

The window WHAT IS PLAYING is always at the top of the right column. Each channel has one row with
the cue's name, a STOP button and a volume control from 0 to 100. The name opens the cue's link in
a new tab. A YouTube video is shown under its row. An audio file has no player of its own there,
because the row already has its controls. When a cue cannot be played, its row says why.

Clicking the title bar folds the window. The sound goes on, and the title bar names what is
playing. The browser remembers the volumes. They start at 70 for music, 50 for ambience and 80 for
effects.

The window is built once and never redrawn while the campaign is open. The page's two-second
refresh therefore cannot move a volume control or restart a cue. Going to the list of campaigns
stops all sound.

The SOUND window groups its slots under MUSIC, AMBIENCE and EFFECTS, and marks the ones that are
playing. ADD A SLOT makes a slot of any of the three kinds.

The volume of a YouTube video is set by messages to its embedded player, which is opened with
`enablejsapi=1`. The page loads no script for this. The player's own volume control still works,
but the row does not follow it. If the player does not answer within ten seconds, the row says so.

## 3. SET THE SCENE

The button is at the top of the NODE window. One click does three things for the node the table is
on:

1. It plays the node's music.
2. It plays the node's ambience.
3. It shows the node's location picture on every phone.

Each of the three is the first `Music`, `Ambience` or `Location` line of the node itself, or else
the first such line of the node's stage. `Graph::scene` in `backend/src/scenario.rs` makes the
choice, and the Keeper's snapshot carries it as `scene`. The snapshot compiles the story's text
again to find it, so a campaign imported earlier needs no new import.

A line under the button says what the click will do. A part that is missing stands in a dashed box:
nothing named, no link, or no picture. The button is disabled when all three are missing. After the
click, the bar at the bottom says what was set, what was already on and what was skipped.

- A cue that is already playing is not started again.
- A picture that is already on the phones is not sent again.
- A missing part changes nothing. The channel goes on with what it was playing, and the phones keep
  what they show.
- Read-aloud text is not sent. It has its own button.

AUTO, beside the button, is off until the Keeper turns it on, and the browser remembers it. When it
is on, moving the table to another node sets that node's scene. Opening a campaign or turning AUTO
on does not set a scene by itself.

## 4. Open choices

- A line written before the first node belongs to the whole story and is not used by the button. In
  the example story, `Low Drone` is such a line. Using these lines as a third fallback would be a
  small change.
- A node with no music and no ambience does not silence the table.

## 5. What was checked

- The Rust tests cover the new line, the choice for a node, and the list of what is missing.
- A story with an `Ambience` line was imported into a running server with `curl`. Its slot was made
  and took a link, an unknown kind was refused, and the snapshot's `scene` followed the table from
  node to node.
- The page's script was run in Node against a small stand-in for the browser's document. The
  channels, the fade, the volume, AUTO, and a refresh in the middle of play did what this page says.

Not checked: any of it in a real browser. That covers the look of the windows, whether sound is
heard, and whether YouTube's player obeys the volume messages.

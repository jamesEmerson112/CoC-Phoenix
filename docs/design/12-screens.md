# Screens — What the Player's Phone and the Keeper's Screen Show (draft)

**Status:** draft for review, 2026-12-24. Nothing here is built.

The feature specs say what the server does. This document says what a person sees and taps. It
lists every screen, what is on it, and how to get from one to the next. It is about structure
only. Colours, type and artwork follow Style A, which the owner chose on 2026-12-24
(`02-feature-roadmap.md` §5.2). The way the screens are built waits on the front-end choice
(open question 131).

---

## 1. Two different devices, two different jobs

**The player has a phone, held in one hand, looked at for a few seconds at a time.** They are
listening to the Keeper, not reading a screen. Everything they need mid-game has to be reachable
with a thumb and readable at a glance.

**The Keeper has more to watch and more to do.** They track every investigator, call for rolls,
apply damage and run chases. A phone is too small for that. The Keeper's screen should be
designed for a tablet or a laptop first, and should still work on a phone for a Keeper who has
nothing else.

The two are different layouts over the same data, not one layout that stretches.

---

## 2. The player's screens

```
Start ──► My investigators ──► Wizard (six steps, already designed)
               │
               ├──► Join a campaign ──► Pick an investigator
               │
               └──► Room ──┬── Sheet        (home during play)
                           ├── Skills
                           ├── History
                           └── Party
```

### 2.1 Start

Shown to someone with no session. Two actions: make an investigator, or sign in. Making an
investigator needs no account (`04-accounts-and-ownership.md` §2), so that is the larger button.

### 2.2 My investigators

A list of the player's investigators, each with name, career, and either "draft" or the campaign
it is in. Tapping a draft reopens the wizard where it stopped. Tapping a finalized investigator
opens its sheet. Below the list: make another, and join a campaign.

A guest sees a banner here asking them to choose a username and password, with the reason: until
they do, these investigators exist only in this browser.

### 2.3 Join a campaign

One field for the six-character code, with large characters and automatic upper case. Then a
list of the player's finalized investigators that are free to join, to pick one. A join link
fills the code in and skips straight to the pick.

### 2.4 The room

The room has four tabs along the bottom edge, where a thumb reaches them. The Sheet tab is where
the player lands and where they spend the session.

**A strip across the top of every tab** shows the four numbers that change: hit points, Sanity,
Luck and magic points. Each shows its current value, and its maximum where it has one. The strip
never scrolls away. When the Keeper changes one, the number shows that it moved and by how much
for a few seconds.

**Sheet tab.** The owner asked on 2026-12-24 that the phone sheet be inspired by the board "Style A
desktop · full investigator record" in the style studies (`02-feature-roadmap.md` §5.2). The
layout below is a proposal that answers this, and the owner has not reviewed it. It takes that
board's windows and stacks them in one column, which makes the tab more than two screens long.
Top to bottom:

1. Identity: the investigator's name, pronouns, age, career and Credit Rating, and any
   conditions, such as a major wound, in plain words. The portrait sits beside it if portraits
   are in scope (open question 132).
2. The eight characteristics in a grid, each with its value and its half and fifth. Tapping one
   starts a roll.
3. Hit points and magic points, each as a track with the current value marked, and the value at
   which a wound is a major wound. MOV, Build, damage bonus and Dodge sit under the tracks.
4. A short list of the investigator's best skills, each with base, value, half and fifth.
   Tapping one starts a roll.
5. The Sanity track and the Luck track, each running from 00 to 99 with the current value
   marked, and a Luck roll button.
6. Hobbies and notes.

The strip repeats four of these numbers on purpose, because the strip is the part that never
scrolls away. The board's decorative picture window is not carried over to the phone.

**Skills tab.** Every skill, with a search box at the top that filters as the player types.
Skills the investigator put points into come first, and the rest follow in alphabetical order.
This is the board's skill table: each row shows base, value, half and fifth, and a trained skill
is drawn with the two colours swapped. A marked skill shows its mark
(`09-skill-improvement.md`). Tapping any skill starts a roll.

**History tab.** The investigator's rolls, wounds and Sanity losses, newest first, each as one
line: "Spot Hidden, hard success", "6 damage, major wound". This is the record a paper sheet
never had.

**Party tab.** The other investigators' name cards and who is connected
(`05-campaign-room.md` §5).

### 2.5 The roll sheet

Starting a roll slides a panel up from the bottom. It does not leave the page.

1. **What is being rolled**, with the three targets in large figures: regular, hard, extreme.
2. **Difficulty**: three buttons, regular chosen by default. Hidden when the Keeper's request has
   already fixed it.
3. **Bonus or penalty dice**: a small control, zero by default.
4. **The number**: a field that opens the numeric keypad, and beside it a "roll for me" button.
5. **Confirm.**

The result replaces the form in the same panel: the level in words, large, with success or
failure. Beneath it are the choices the server offers (`07-roll-recording.md` §4), each as a
button that says what it costs: "Spend 3 Luck for a hard success", "Push the roll". A button that
spends Luck asks for a second tap, because Luck does not come back.

The player should be able to enter a roll in two taps and two digits: tap the skill, type the
number, confirm.

### 2.6 Prompts from the Keeper

When the Keeper asks for something, the phone shows it over whatever tab is open.

| The Keeper does this | The phone shows |
|---|---|
| Asks for a roll | The roll sheet, already filled in with the skill and difficulty. |
| Calls a Sanity check | "Sanity check", then the roll, then the loss, one step at a time (`08-sanity-tracker.md` §2). |
| Starts an improvement phase | A list of marked skills to work through (`09-skill-improvement.md` §4). |
| Starts a chase | The chase screen (§2.7), for as long as the chase runs. |

**More than one at once.** Prompts queue. The phone shows the oldest first and a count of the
rest.

**A prompt can be put aside.** The player can close a prompt to look something up on their sheet.
A marker stays on screen until they answer it. A prompt that is closed and forgotten is the main
way a table stalls, so the marker should be hard to miss.

**A prompt goes away by itself** when the Keeper closes the request.

### 2.7 The chase screen

The track runs up the screen, with the quarry toward the top. Each location is a row holding the
participants who are in it. An obstacle sits on the line between two rows. The player's own
investigator is marked.

Below the track, on the player's turn only, are their actions with the number of movement actions
left: move on, be cautious, help, do something else, stop (`10-chase-tracker.md` §5). When it is
not their turn, that space says whose turn it is.

After an obstacle roll the same space shows the result, with a button to accept it and a button
for each Luck spend on offer. Nothing moves until the player accepts.

### 2.8 Things every player screen does

- **Says when it is offline.** A bar across the top, and every action disabled
  (`06-live-sheet-and-play-state.md` §8).
- **Catches up by itself.** On reconnecting, the screen fetches the current state and the list
  of what is waiting on the player (`07-roll-recording.md` §7), and redraws. The player does
  nothing.
- **Keeps what was typed.** A half-entered roll survives a dropped connection and a locked
  screen.
- **Uses the numeric keypad** for every number.
- **Works in portrait.** Nothing requires turning the phone.

---

## 3. The Keeper's screens

```
My campaigns ──► Campaign ──┬── Table         (home during play)
                            ├── Scenario      (the story diagram and the current node)
                            ├── Chase         (when one is running)
                            └── Settings      (join code, members, rules)
```

### 3.1 Table

The Keeper's home during play. One row per investigator.

| In each row | |
|---|---|
| Name, and the player's username | Greyed when that player is not connected. |
| HP, Sanity, Luck, MP | Current and maximum. |
| Conditions | Major wound, unconscious, insane, and so on. |
| Last roll | What it was and how it went. |
| Waiting on | Any prompt that player has not answered. |

Tapping a row opens that investigator's full sheet and history beside the table, not in place of
it.

**The actions the Keeper uses most sit above the table**, and each can target one investigator,
several, or all:

- Ask for a roll.
- Call a Sanity check.
- Apply damage. Heal.

Less frequent actions sit in a menu: award Luck, set a condition, correct a number, void the last
change, reset the day, start an improvement phase, start a chase.

**A feed down one side** shows everything as it happens: rolls, losses, conditions. After a
reload it is filled from the campaign's history (`06-live-sheet-and-play-state.md` §7). Things that
need the Keeper's attention stay pinned at the top of it until dismissed: a failed pushed roll, a
major wound that needs a CON roll, an investigator who has just gone insane.

### 3.2 Asking for a roll

A small form: pick the skill or characteristic, the difficulty, any bonus or penalty dice, and
who rolls. The skill picker should remember the Keeper's most used choices, since a handful of
skills account for most rolls.

Two switches sit under the form, both on by default: "can be pushed" and "Luck can be spent". The
Keeper turns the first off for an attack roll in a fight, which the rules do not let a player push
(`07-roll-recording.md` §7).

After sending, the form turns into a results panel that fills in as players answer.

### 3.3 Scenario

The diagram from `03-scenario-format.md`, with the current node highlighted. Beside it, the
current node's text: the read-aloud passage with a "send to players" button, the Keeper's notes,
and the exits. Each roll in the node is a button that asks for that roll. Tapping an exit, or any
node in the diagram, makes it the current node.

Players never see this screen or anything from it, apart from read-aloud text the Keeper sends.

### 3.4 Chase

The same track the players see, with everything the players do not: every participant's MOV and
actions remaining, hidden obstacles, and the extras' ratings. The active participant is
highlighted and their actions are buttons. Every number on the screen can be edited by hand
(`10-chase-tracker.md` §5).

### 3.5 Settings

The join code and the join link, with a button to replace the code. The member list, with remove.
The rule settings from `07-roll-recording.md` §10 and `09-skill-improvement.md` §6. Archive.

---

## 4. Rules that apply to every screen

- **Text is readable at arm's length.** The four changing numbers and a roll's result are the
  largest things on the screen.
- **Tap targets are finger-sized**, about 44 CSS pixels at least, with space between them.
  Mis-tapping "push" for "spend Luck" is not a small mistake.
- **Nothing depends on colour alone.** A success and a failure differ in words and shape as well.
  Tables are often dim, and some players cannot tell red from green.
- **Anything that cannot be undone asks first.** Spending Luck, pushing a roll, finalizing an
  investigator.
- **The screen never shows a number the server has not confirmed.** After a tap, the button shows
  that it is working until the answer arrives. Showing the expected result early and correcting
  it afterwards would be wrong at exactly the moments that matter.
- **The fan-policy notice is one tap away** from every screen, on an About page
  (`02-feature-roadmap.md` §6).

---

## 5. Order of work

The screens follow the features, so this is the roadmap's order seen from the front end.

1. Start, sign-in, My investigators, and the wizard rebuilt on the chosen stack.
2. Join a campaign, and the room with the Party tab only.
3. The Sheet and Skills tabs, read-only, with the strip of four numbers. The Keeper's Table with
   damage and healing.
4. The roll sheet, and the Keeper's roll request with its results panel. The History tab.
5. Prompts: the queue, putting one aside, and the marker.
6. The Sanity check steps and the improvement phase list.
7. The chase screens.
8. The Keeper's Scenario screen.

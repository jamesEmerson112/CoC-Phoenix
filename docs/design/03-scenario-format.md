# Scenario Format — Markdown story files that compile to a branch diagram (draft)

**Status:** draft for review, 2026-12-24. The compiler is built, as `backend/src/scenario.rs`,
with the prop lines of §1.6. `15-play-table-slice.md` says how a story file is imported and run.

The Keeper writes a scenario as one Markdown file. A small set of rules gives some lines a
meaning: this heading is a story node, this list item is an action that leads to another node,
this list item is a roll with different results. A compiler reads the file and produces a graph
of nodes and edges, and from the graph a diagram of every branch.

The format has three goals. A file must be quick to type. It must read well as plain Markdown,
with no tool at all. And the rules must be strict enough that a program can find mistakes, such
as a link to a node that does not exist.

---

## 1. The rules

A scenario file is ordinary Markdown. Nine line shapes carry meaning. Everything else is Keeper
notes.

| You write | It means |
|---|---|
| `# Title` (the first one in the file) | The scenario's title. |
| `## Heading` | A **node**: one situation in the story. The first node in the file is the start. |
| `# Stage 1: Name` | A **stage**: a stretch of the story that shares one environment. Every node after it belongs to it, until the next stage heading. |
| `> text` | **Read-aloud** text, written to be read or shown to the players. A bare `>` line inside a block starts a new paragraph. |
| `- [label](#node-id)` | An **exit**: something the investigators can do, and the node it leads to. |
| `- Roll **Skill** (difficulty)` followed by indented `- result: ...` lines | A **roll** whose results lead to different places. |
| `- Sanity N/N` | A **sanity check** that happens in this node, with the loss on a pass and on a fail. |
| `- Character **Name**`, and the same with `Location`, `Item`, `Music` or `Sound` | A **prop**: a person, a place, a thing, a piece of music or a sound effect that this node uses. |
| `- Smell: text`, and the same with `Sight`, `Hearing`, `Touch` or `Taste` | A **sense**: what the investigators see, hear, smell, feel or taste in this stage or node. |

### 1.1 Nodes and their ids

A node runs from its `## ` heading to the next `## ` heading. Its id is made from the heading
text: lower-case it, remove every character that is not a letter, a digit, a space or a hyphen,
then turn each space into a hyphen. `## The Night Guard` has the id `the-night-guard`.

In the ordinary case this matches the rule in GitHub's documentation for heading anchors: lower
case, spaces turned into hyphens, punctuation removed. So the links in a scenario file work when
the file is viewed on GitHub or in an editor's Markdown preview. I did not try unusual headings
on GitHub itself, such as one with an underscore in it.

Two nodes with the same id are an error. GitHub would give the second heading a numbered anchor.
This format refuses it, because a link to a repeated heading is almost always a mistake.

Headings of level three and below (`###`) have no meaning and can be used freely inside a node's
notes.

Text between the title and the first node is the scenario's synopsis, for the Keeper.

### 1.2 Exits

An exit is a top-level list item that contains one link whose target starts with `#`. The link
text is the label of the action. Any text after the link is a Keeper remark about that exit.

```markdown
- [Speak to the night guard](#the-night-guard) He is bored and wants company.
```

A list item with no such link and no keyword is an ordinary Keeper note.

### 1.3 Rolls

A roll is a top-level list item that starts with the word `Roll`, then the skill or
characteristic name in bold, then an optional difficulty in round brackets: `(hard)` or
`(extreme)`. No bracket means regular difficulty.

Its results are the list items indented beneath it. Each starts with a result word and a colon.

```markdown
- Roll **Persuade**
  - pass: [He gives up the gate code](#row-c)
  - fail: [He sends them away](#the-back-fence)
```

The result words are `pass` and `fail`, plus the optional narrower words `critical`, `extreme`,
`hard` and `fumble`. When a roll is resolved, the narrowest word that matches is used. A critical
success uses `critical` if it is written and `pass` if it is not. A fumble uses `fumble` if it is
written and `fail` if it is not.

A result can hold a link, which makes it an edge to another node. It can also hold plain text
with no link, which means the story stays in this node and the text says what happens.

### 1.4 Sanity checks

```markdown
- Sanity 1/1D4
```

The first amount is lost on a successful Sanity roll and the second on a failed one. Each amount
is a whole number or a dice expression. The amounts are the Keeper's own.

### 1.5 Endings

A node with no exits and no linked roll results is an ending. Nothing has to be written to mark
it.

### 1.6 Props: people, places, things, music and sound

```markdown
- Character **The Night Guard** Bored, lonely, and afraid of losing the job.
- Location **Row C** A long row of orange roller doors.
- Item **The Ledger** A cash book with names in three hands.
- Music **Low Drone** https://www.youtube.com/watch?v=XXXXXXXXXXX Plays under the whole yard.
- Ambience **Night Wind**
- Sound **Chain Rattle**
```

A prop line is a list item that starts with one of six words: `Character`, `Location`, `Item`,
`Music`, `Ambience` or `Sound`. `Ambience` was added on 2026-12-25, and
`18-scene-and-ambience.md` covers it. `SFX` means the same as `Sound`. The name follows in bold. Anything after the
name is a remark for the Keeper. On any prop line, the first word that starts with `http://` or
`https://` is taken as the prop's link and left out of the remark.

A prop names something the table will want to see or hear. Importing a story makes one empty
**picture slot** for each character, location and item, and one empty **sound slot** for each
piece of music, each ambience and each sound effect. The Keeper fills a picture slot by pasting a picture into
it, and fills a sound slot by pasting a link. The slots are placeholders: a story can be written
and run before a single picture or link exists.

A prop's id is its name turned into an id by the rule for node ids in §1.1, kept apart for each
of the six kinds. The same name on two lines is the same prop. Naming a prop in a second node
does not make a second slot. It records that the second node uses it too, so the Keeper's screen
can put the right slots in front of the Keeper when the table reaches that node.

A prop line written before the first node belongs to the whole story and to no single node.

A prop line with no bold name is an error. So is a name that gives an empty id.

### 1.7 Stages and the five senses

```markdown
# Stage 2: Inside the Yard

The rows behind the office. Use these whenever a player asks what it is like in here.

- Sight: Long rows of orange roller doors under sodium lamps.
- Hearing: A loose chain knocking on a gate post.
- Smell: Wet concrete, and something sweet under it.
- Touch: Cold door metal, gritty with rust.
- Taste: Diesel on the air at the back of the throat.
- Location **The Yard** The whole lot, seen from the office roof.

## Row C
```

A story can be cut into **stages**. A stage heading is a second `# ` line whose first word is
`Stage`. Any other second `# ` line is still an error, because one file is one story. The whole
heading is the stage's title, and its id is made from the title by the rule in §1.1. Every node
after a stage heading belongs to that stage, until the next stage heading. Nodes written before
the first stage heading belong to no stage. A story does not need stages.

A stage describes its environment through the **five senses**. A sense line is a list item that
starts with a sense word and a colon. The words are `Sight` or `See`, `Hearing` or `Hear`,
`Smell`, `Touch` or `Feel`, and `Taste`. The colon is what tells `Hear:` from the prop word
`Sound`. A sense line with nothing after the colon is ignored, so the gaps report still lists
that sense as missing.

The lines between a stage heading and its first node belong to the stage: plain text is the
stage's notes, sense lines are its senses, and prop lines are its props. A stage's prop is a
slot like any other, and the Keeper's screen offers it at every node of the stage.

A sense line can also be written inside a node. It adds to the stage's line for that sense
while the table is at that node. Use it for the one room that smells different.

Senses are for the Keeper. They are prompts for describing the place aloud, and they are never
sent to the players' phones. Text meant to be shown to the players is read-aloud text.

The diagram of §3 does not show stages. The Keeper's screen lists the nodes under their stage
headings instead.

### 1.8 Clues, timed events and time costs

Three line shapes were added on 2026-12-25. A story written before them is still valid and
means the same.

```markdown
- Clue **The Torn Ticket** Dated tomorrow. The ferry has not run for a year.
- At **day 2, 06:30** [The mail boat comes](#the-pier) From wherever they are.
- [Search the ticket hut](#the-ticket-hut) (30 min) The lock is stiff.
```

- A **clue line** names something the investigators can find. The Keeper marks each clue
  hidden, hinted or found during play. It is not an exit. `17-clue-file-and-clue-states.md` §3
  gives its rules.
- A **timed event** starts with `At` and a time in bold, on the 24-hour clock, with day 1
  meant when no day is written. When the game clock reaches it, the Keeper's screen offers a
  button that moves the table to its node. It counts wherever the table is, so it is how a
  story says that a node can be reached from anywhere at a set time.
- A **time cost** is a mark in brackets straight after an exit's link. Taking that action
  moves the game clock on by that much.

`19-game-clock-and-action-timeline.md` §2 gives the rules of the last two. In the compiled
graph of §4, clues are in `clues`, timed events in `timedEvents`, and an exit's cost in its
`costMinutes`.

---

## 2. What the compiler checks

**Errors, which stop compilation**

- A link to a node id that does not exist.
- Two nodes with the same id.
- A roll with no result lines, or a result word that is not in the list in §1.3.
- A file with no nodes.
- Two stages with the same id.

These are the main errors. §7 lists the rest, which come from a single malformed line, such as
a roll with no bold subject or a Sanity line with one amount.

**Warnings**

- A node that cannot be reached from the start node.
- A roll with a linked result that has `pass` but no `fail`, or the reverse. One branch of the
  story would lead nowhere. A roll whose results are all plain text is exempt.
- A stage with no nodes under it.

Loops are allowed. A story can lead back to a node it has already visited.

---

## 3. A worked example

The story below is invented for this document.

```markdown
# The Night Shift at Harrow Self-Storage

A tenant has stopped paying for unit 14 and the owner wants to know what is inside before
he clears it. The investigators are asked to look tonight.

## The Call

> Your phone lights up a little after eleven. It is Mr. Okafor from the storage yard, and
> he is whispering.

He will not say what he heard. He only asks them to come.

- [Drive out to the yard](#the-front-gate)

## The Front Gate

The gate is chained. A light is on in the guard's cabin.

- [Speak to the night guard](#the-night-guard) He is bored and wants company.
- [Go round to the back fence](#the-back-fence)

## The Night Guard

He was told to let nobody in after ten.

- Roll **Persuade**
  - pass: [He gives up the gate code](#row-c)
  - fail: [He sends them away](#the-back-fence)

## The Back Fence

Three metres of wire, and a camera on the corner post.

- Roll **Climb**
  - pass: [Over and into the yard](#row-c)
  - fail: [The camera turns](#caught-on-camera)

## Row C

> Every door in the row is the same dull orange. Unit 14 is the only one that is warm
> to the touch.

- Roll **Spot Hidden** (hard)
  - pass: There are fresh scratches under the door of unit 15 as well.
- [Open unit 14](#unit-14)

## Unit 14

- Sanity 1/1D4
- [Take the ledger and leave](#the-ledger)
- [Wait for the tenant](#the-tenant-returns)

## The Ledger

They leave with the tenant's ledger. The names in it start the next scenario.

## The Tenant Returns

Headlights sweep the row at three in the morning.

## Caught on Camera

The yard's alarm company calls the police. The investigators have ten minutes.
```

That file compiles to this diagram.

```mermaid
flowchart TD
    n_the_call(["The Call"])
    n_the_front_gate["The Front Gate"]
    n_the_night_guard["The Night Guard"]
    n_the_night_guard_r1{"Persuade"}
    n_the_back_fence["The Back Fence"]
    n_the_back_fence_r1{"Climb"}
    n_row_c["Row C"]
    n_unit_14["Unit 14<br>Sanity 1/1D4"]
    n_the_ledger(["The Ledger"])
    n_the_tenant_returns(["The Tenant Returns"])
    n_caught_on_camera(["Caught on Camera"])

    n_the_call -->|"Drive out to the yard"| n_the_front_gate
    n_the_front_gate -->|"Speak to the night guard"| n_the_night_guard
    n_the_front_gate -->|"Go round to the back fence"| n_the_back_fence
    n_the_night_guard --> n_the_night_guard_r1
    n_the_night_guard_r1 -->|"pass"| n_row_c
    n_the_night_guard_r1 -->|"fail"| n_the_back_fence
    n_the_back_fence --> n_the_back_fence_r1
    n_the_back_fence_r1 -->|"pass"| n_row_c
    n_the_back_fence_r1 -->|"fail"| n_caught_on_camera
    n_row_c -->|"Open unit 14"| n_unit_14
    n_unit_14 -->|"Take the ledger and leave"| n_the_ledger
    n_unit_14 -->|"Wait for the tenant"| n_the_tenant_returns
```

### 3.1 How the diagram is produced

- Each node becomes a box. Its diagram id is `n_` followed by the node id with hyphens turned
  into underscores. The prefix keeps a node called "End" from colliding with a word Mermaid
  reserves: its documentation says a lower-case `end` as a node id closes a subgraph.
- The start node and every ending are drawn with rounded ends.
- Each exit becomes an arrow labelled with the link text.
- Each roll that has at least one linked result becomes a diamond, joined to its node by a plain
  arrow. Each linked result becomes an arrow from the diamond, labelled with the result word.
- A roll with no linked result is not drawn, because it does not change where the story goes.
  The Spot Hidden roll in Row C is an example.
- The number at the end of a diamond's id is the roll's position among all the rolls in its
  node, counting the ones that are not drawn. Drawing or hiding one roll never renames another.
- A sanity check is added as a second line in the node's box, after a `<br>`, which is the line
  break Mermaid's flowchart documentation shows.
- The order of the lines is fixed, so that the same file always gives the same text. Boxes
  come first, in the order of the nodes in the file, each diamond straight after its node.
  Arrows follow, node by node, in the order their lines appear in the file.

The diagram language is Mermaid. GitHub's documentation and VS Code's, both read on 2026-12-24,
say that GitHub and VS Code's built-in Markdown preview draw Mermaid blocks with no setup.

**How far this example has been checked.** A throwaway script read the example by the rules in
§1, §2 and §7 and built the diagram by the rules above. It found 9 nodes, the start and the
three endings named in §8, no errors and no warnings, and its diagram matched the one printed
here line for line. A second throwaway script, written separately from the rules alone, then
ran the behaviours listed in §8, and they held. Writing it showed five places where the rules
did not say what to do, and §3.1 and §7 now say. That shows the example, the rules and the test list
agree with each other. It does not show that Mermaid draws the block, which I have not run.

---

## 4. The compiled graph

The compiler's main output is data. The diagram is one view of it. A shape like this is enough
for the diagram, for a Keeper screen, and for sending a roll to players' phones later.

```jsonc
{
  "title": "The Night Shift at Harrow Self-Storage",
  "synopsis": "A tenant has stopped paying ...",
  "startNodeId": "the-call",
  "nodes": [
    {
      "id": "the-night-guard",
      "title": "The Night Guard",
      "readAloud": [],
      "keeperNotes": "He was told to let nobody in after ten.",
      "exits": [],
      "rolls": [
        {
          "subject": "Persuade",
          "difficulty": "regular",
          "results": [
            { "level": "pass", "text": "He gives up the gate code", "target": "row-c" },
            { "level": "fail", "text": "He sends them away", "target": "the-back-fence" }
          ]
        }
      ],
      "sanityChecks": [],
      "props": [
        { "kind": "character", "name": "The Night Guard", "slug": "the-night-guard",
          "remark": "Bored, lonely, and afraid of losing the job.", "url": null }
      ],
      "isEnding": false
    }
  ],
  "props": [],
  "diagnostics": []
}
```

The example shows one roll and no exits. An exit holds `label`, `target` and `remark`. A roll
holds a `remark` too. A remark is an empty string when the line has none, and so is the `title`
when the file has no title line. A node's `props` are the prop lines of §1.6 written in it. The
graph's own `props` are the ones written before the first node. A prop's `kind` is `character`,
`location`, `item`, `music` or `sound`, and its `url` is null when the line has no link.

The graph also holds `stages`, a list that is empty when the story has none. A stage holds its
`id`, `title`, `notes`, `senses`, `props` and `nodeIds`. A node holds `stageId`, which is null
for a node outside every stage, and its own `senses`. One sense line is
`{ "sense": "smell", "text": "…" }`, where `sense` is `sight`, `hearing`, `smell`, `touch` or
`taste`. A bare `>` line inside a read-aloud block is kept as a blank line in that block's text.

The source text stays the record. The graph is always rebuilt from it and is never edited
directly, in the same way that a sheet is a projection over signup answers.

---

## 5. Where it fits in the app

The work splits into four stages. Each one is useful without the next.

1. **Compiler only.** Text in, graph and Mermaid out, as a pure module beside the existing rules
   modules in `backend/src/`. It needs no database and no accounts, so it can be written at any
   time. Kept pure, it can also be compiled to WebAssembly the way the prototype compiles the
   rules modules, which would give a live diagram while typing.
2. **Keeper's scenario page.** The Keeper pastes or uploads a file into a campaign and sees the
   diagram and any errors. Needs the campaign feature (`02-feature-roadmap.md` §4.2).
3. **Current node during play.** The Keeper marks which node the table is in. A button sends that
   node's read-aloud text to the players' phones.
4. **One-tap rolls.** A roll line in the current node becomes a button that asks the players for
   that roll. Needs roll recording (`02-feature-roadmap.md` §4.4).

**Visibility.** A scenario is Keeper-only. Players never receive the file, the graph or the
diagram. The one exception is read-aloud text, and only after the Keeper sends it.

**Storage.** One row per scenario: the campaign it belongs to, the source text, and the compiled
graph as JSON.

**Ownership of the text.** A scenario the Keeper wrote is theirs. A published scenario typed in
for private use stays private to that campaign and must never be shareable, for the reasons in
`21-licensing-and-ip.md`.

**Relation to the research docs.** `30-session-scene-and-game-time.md` §1.1 has a `Scenario`
entity and a `Scene` entity. A scenario file is the script for a `Scenario`. A node is a planned
situation, and a `Scene` is what actually happened at the table. Whether entering a node should
open a `Scene` record is question 136.

---

## 6. Left out of the first version

These are likely to be wanted. Each one can be added as a new keyword at the start of a list
item, so files written for the first version stay valid.

- **Things the investigators carry or know.** A line such as `- Gain: gate code`, and exits that
  need it. This turns the graph into a graph with state and makes "which endings are reachable"
  a harder question. Question 135.
- **Clues** as a separate kind of exit, drawn with a different arrow, so the Keeper can check
  that every important node can be found in more than one way. A clue line exists since
  2026-12-25 (§1.8), but it is not an exit and the compiler makes no such check.
- **Chase and combat nodes** that open the matching tracker.
- **Handouts as text** attached to a node. Pictures are in: a `Character`, `Location` or `Item`
  line makes a picture slot. See §1.6.
- **Statistics for non-player characters.** A `Character` line gives a name, a remark and a
  picture slot. It does not give the character any numbers.
- **Map positions** for nodes, once maps exist.

Converting a second story from rough notes on 2026-12-24 found four more. The story imported and
ran, and each of these had to be written as plain Keeper notes.

- **A node that can be reached from anywhere.** The notes said that the causeway floods at six
  and strands the investigators wherever they are. No line shape says that. The node was written
  with no exit leading to it, and the compiler warns that it cannot be reached. Question 152.
  The timed event of §1.8 now covers the case with a set time, as this one has. An alarm that
  can go off at any moment still has no line.
- **A Sanity check that follows a roll result.** A Sanity line belongs to a node. A loss that
  happens only when a roll is passed has to be written into the result's text, or given a node of
  its own. Question 153.
- **A clock.** Notes such as "the climb costs half an hour" have nowhere to go but the Keeper's
  notes, and nothing counts the time. Question 154. The game clock and the time cost of §1.8
  now cover this.
- **Named handouts.** A node can hold several read-aloud passages, and each is sent to the
  phones on its own, so a letter or a page of a logbook can be a second passage. It has no name
  of its own. Question 155. Since 2026-12-25 the phone's clue file gives such a passage the
  title of its node. A name of its own in the story file is still open.

Two things in the notes fitted without a new rule. A choice of skills, such as "Spot Hidden, or
Track would also do", is one roll line with the second skill in its remark. An exit that needs
something, such as "only if they took the key", is an exit with that in its remark.

---

## 7. Parsing details

The rules in §1 are written so that every line can be classified by looking at its start. That
makes a hand-written, line-by-line parser practical, with no Markdown library. The details below
are the cases such a parser has to settle.

**Lines the parser must skip**

- Everything inside a fenced code block, from a line starting with three backticks to the next
  one. Without this rule the example in §3 of this document would itself be read as a scenario
  with a `##` heading on every node. This is the easiest mistake to make.
- A heading or list marker that does not start at the first column, except for the indented
  result lines of a roll.

**Headings**

- Only `# ` and `## ` at the first column carry meaning. A second `# ` line is an error: one file
  is one scenario.
- A heading that produces an empty id, such as one made only of punctuation, is an error.
- Trailing `#` characters and surrounding spaces are removed before the id is made.
- Anything before the title line is ignored. A file with no title line compiles, with an empty
  title.

**List items**

- A list item starts with `- ` or `* ` at the first column.
- An item with **two or more** links to nodes is an error. An exit leads to one place.
- A link to a node inside ordinary prose, outside a list item, is a cross-reference for the
  Keeper. It is not an edge and is not drawn. Its target is still checked.
- A link whose target does not start with `#` is an ordinary web link and is ignored.

**Rolls**

- The word `Roll` and the result words are matched without regard to case.
- The subject is the text between the first pair of `**`. A roll line with no bold text is an
  error.
- A difficulty other than `hard` or `extreme` in the brackets is an error.
- Any text after the subject and its bracket is a Keeper remark, as it is on an exit.
- Result lines are the list items indented by at least two spaces directly under the roll. The
  same result word twice in one roll is an error.
- A result line holds at most one link to a node. Two is an error, as it is for an exit.
- A blank line ends the roll.

**Sanity checks**

- The word `Sanity` is matched without regard to case, like `Roll`.
- The two amounts are separated by one `/` with no spaces. Each is a whole number or a dice
  expression of the form the sanity tracker accepts (`08-sanity-tracker.md` §3), so one parser
  serves both.

**Read-aloud text**

- Consecutive `>` lines are one block. A blank line starts a new block.

**Everything else** inside a node is Keeper notes and is kept as written, so that the Keeper's
screen can show it with its own Markdown formatting.

**Line endings.** Files written on Windows end lines with a carriage return and a line feed. The
parser must accept both forms.

**Every diagnostic carries a line number.** An error that says "link to a node that does not
exist" is of little use in a 600-line scenario without one.

**Labels in the diagram.** A heading or link text can contain a double quote, which would end a
quoted Mermaid label early. Mermaid's flowchart documentation gives an entity form for it,
`#quot;`, with the example of a quoted label that contains one. I read that on 2026-12-24 and did
not run it, so check it when writing the emitter.

---

## 8. Behaviours to test

**Structure**

- The worked example in §3 compiles with no errors and no warnings.
- It has 9 nodes, the start node is `the-call`, and the endings are `the-ledger`,
  `the-tenant-returns` and `caught-on-camera`.
- A file with no `##` heading is an error.
- A second `#` title is an error.
- Text between the title and the first node becomes the synopsis.

**Ids**

- `## The Night Guard` has the id `the-night-guard`.
- `## Unit 14!` has the id `unit-14`.
- Two headings that produce the same id are an error that names both lines.
- A `##` line inside a fenced code block creates no node.

**Exits**

- A list item with one node link is an exit with that label and target.
- Text after the link becomes the exit's remark.
- A link to a missing node is an error with the line number.
- A list item with two node links is an error.
- A list item with a web link and no node link is a note.

**Rolls**

- A roll with `pass` and `fail` links gives two results with the right targets.
- `(hard)` sets the difficulty. No bracket means regular. `(impossible)` is an error.
- A result with text and no link has no target.
- A roll with no result lines is an error.
- The same result word twice is an error.
- A roll with a linked `pass` and no `fail` is a warning. A roll whose results are all text is
  not.
- A result word that is not in the list is an error. `ROLL` and `PASS` in capitals work.
- A roll line with no bold subject is an error.
- Text after the subject and bracket is kept as a remark and is not an error.
- A result line with two node links is an error.
- A blank line between a roll and its results leaves the roll with no results, which is an
  error.

**Sanity checks**

- `- Sanity 1/1D4` parses to the two amounts.
- `- Sanity 1D4` and `- Sanity 1 / 1D4` are errors.

**Reachability**

- A node no exit or result leads to, other than the start, gives a warning.
- A loop back to an earlier node compiles with no warning.

**The diagram**

- The Mermaid text for the worked example matches §3 line for line.
- A node called "End" is emitted as `n_end`.
- A double quote in a heading comes out as `#quot;` in the label.
- A roll with no linked result adds no diamond.

**Stages and senses**

- A story with three stage headings has three stages, and each node belongs to the stage above
  it. A node before the first stage heading belongs to none.
- A stage keeps its own notes, senses and props. A sense line inside a node stays with the node.
- A stage's prop is listed once for every node under the stage.
- Two stages with the same id are an error. A stage with no nodes is a warning.
- A story without stages compiles as before, with an empty list of stages.
- A bare `>` line starts a new paragraph in the same read-aloud block.

**Round trip**

- The same file with Windows line endings gives the same output.
- Compiling the same text twice gives identical output. This is the same guarantee the signup
  allocator makes, and it is what lets a stored graph be rebuilt from its source at any time.

---

## 9. Order of work for the compiler

1. Split the text into nodes by heading, with ids and line numbers. Skip fenced code blocks.
2. Exits, and the check for missing targets.
3. The Mermaid emitter for nodes and exits. From here on every step can be seen in a diagram.
4. Rolls and their results, and the diamonds.
5. Read-aloud blocks, Keeper notes and the synopsis.
6. Sanity checks.
7. Reachability, endings, and the warnings.
8. The JSON form of the graph in §4.

---

## 10. A template to copy

The format is ordinary Markdown, so a story can be written in it today, before any compiler
exists. On GitHub and in VS Code's preview the links between nodes already work, because a node's
id is the same as its heading's anchor.

Copy the block below into a new file and replace the invented text. Everything in it is a
placeholder.

```markdown
# The Title of the Scenario

Two or three sentences for the Keeper: what is really going on, and what the investigators are
asked to do.

- Character **Someone in the Whole Story** A remark for the Keeper about them.
- Music **A Theme for the Whole Story**

# Stage 1: The First Place

A line or two for the Keeper about this part of the story.

- Sight: What they see here.
- Hearing: What they hear.
- Smell: What they smell.
- Touch: What they feel on the skin or underfoot.
- Taste: What they taste on the air.

## The Opening

> Text to read aloud to the players.

- Location **The Opening Place** What it looks like, for whoever finds the picture.
- Sound **A Sound Heard Here**

Notes for the Keeper. Anything that is not a list item or a quote is a note.

- [The first thing they might do](#a-second-place)
- [The other thing they might do](#a-third-place) A remark for the Keeper about this choice.

## A Second Place

- Roll **Spot Hidden**
  - pass: [They find the way in](#a-third-place)
  - fail: They find nothing, and can try something else.
- [Leave and go round the back](#a-third-place)

## A Third Place

> What they see when they arrive.

- Sanity 0/1D3
- Roll **Stealth** (hard)
  - pass: [They get out unseen](#an-ending)
  - fail: [They are noticed](#another-ending)

## An Ending

What happens, and what it sets up for next time.

## Another Ending

What happens instead.
```

**Three habits that keep a file valid**

- Give every node a different heading. Two headings with the same words are the same id.
- When a heading is renamed, every link to it has to be renamed too. The compiler reports a link
  to a missing node. Until it exists, a broken link is a link that does nothing when clicked in
  the preview.
- Write the link target as the heading in lower case with hyphens for spaces and the punctuation
  dropped: `## The Night Guard's Cabin` is `#the-night-guards-cabin`.

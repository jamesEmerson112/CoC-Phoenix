# Start Here — The Design Docs After Signup

**Written:** 2026-12-24. Everything in `02` to `14` is a draft for review. Later the same day a
first slice of it was built at the owner's request: `15-play-table-slice.md` says what runs and
how it differs from these drafts. The rest is not built.

This page says what each document is for, the order to read them in, and the decisions that are
yours to make. It is the only one of these documents meant to be read first.

---

## 1. Reading order

Read `02` first. After that, read a feature's spec when you are about to build that feature.

| Read | Document | What it is |
|---|---|---|
| first | `02-feature-roadmap.md` | The seven features, the order to build them in, and why that order. |
| when planning the phone screens | `12-screens.md` | What the player's phone and the Keeper's screen show. |
| when you want to write a story | `03-scenario-format.md` | The Markdown story format and the diagram it produces. Usable today as plain Markdown. |
| before building feature 1 | `04-accounts-and-ownership.md` | Guests, sign-in, who owns an investigator. |
| before building feature 2 | `05-campaign-room.md` | The room, the join code, live updates to phones. |
| before building feature 3 | `06-live-sheet-and-play-state.md` | Current HP, Sanity, Luck and MP, damage, undo. |
| before building feature 4 | `07-roll-recording.md` | Typing in a d100, the result, Luck, pushing. |
| before building feature 5 | `08-sanity-tracker.md` | Sanity checks, losses, insanity. |
| before building feature 6 | `09-skill-improvement.md` | Marks and the improvement phase. |
| before building feature 7 | `10-chase-tracker.md` | Chases on foot. |
| any time after feature 1 | `11-shareable-sheet.md` | A read-only link and a print view. |
| while building anything | `13-names-and-routes.md` | One list of every route, message, event, condition and setting. |
| while building anything | `14-code-map.md` | Where each feature lands in `backend/`, and which existing files change. |
| when you want to run a table | `15-play-table-slice.md` | The slice that is built: starting it, the two screens, and filling in a story, its pictures and its sounds. |

`01-signup-wizard-spec.md` is the earlier spec for the signup wizard, which is built.

---

## 2. Decisions that are yours

Each spec had to assume answers to write anything down. The larger assumptions are recorded as
open questions in `docs/context/90-backend-implications.md` §E, numbers 128 to 151. Smaller
choices are stated in the spec where they are made. These are the ones where a different
answer changes the most text. The third column is what the specs follow now.

| # | Decision | The specs assume | If you choose otherwise |
|---|---|---|---|
| 131 | What the phone screens are built with | Not assumed. The roadmap recommends Leptos, which is Rust, and lists two alternatives. | Nothing in `04` to `11` changes. They describe the server. |
| 128 | How a player signs in | A username and a password. No email address. A new player starts as a guest and picks a name at the end of the wizard. | `04` is rewritten. Nothing after it changes, because the rest only needs "the current user". |
| 129 | One investigator in more than one campaign | No. One campaign at a time. | Current HP and Sanity would exist once per campaign. One index goes in `05` and one key changes in `06`. |
| 130 | How much history to keep | A simple log of what happened, plus the current numbers. The Keeper can undo the latest change to a number. | The research docs describe a much larger design with replay and rewind. `06` would be rewritten around it. |
| 133 | A combat tracker | Left out. You did not say either way. | A new spec. The damage rules in `06` and the roll rules in `07` are what it would stand on. |
| 140 | Who sees a roll | Everyone sees that a roll happened and how it went. Only the roller and the Keeper see the number. Sanity rolls stay private. | A few lines in `07` and `08`. |
| 148 | Luck on chase rolls | Allowed. So a chase roll is made in one step and takes effect in a second, after the player has had the chance to spend Luck. | Forbidding it removes that second step from `10`. |
| 132 | Artwork | Decided on 2026-12-24: Style A from your style studies. See `02` §5.2. | Portraits and AI-made images are still open. |

Three readings of what you said are built in. Tell me if I heard any of them wrong.

- **Dice.** The app records dice rolled at the table and does not replace them. It can also roll
  a d100 for a player who asks. `07` supports both, so nothing changes whichever you meant.
- **Roles.** There are two, Keeper and player.
- **Content packs** are left out.

---

## 3. Two things I was not sure I heard correctly

**"There should be an artifact as well."** I first took this to mean artwork. You meant your
design artifact, "Investigator Sheet Style Studies", and on 2026-12-24 you chose Style A from
it for the investigator sheet and the Keeper's screens. `02` §5.2 records the choice. Open
question 132 keeps the two parts that are still open.

**The fan-policy notice.** You said to forget it, and I have parked it: no feature here builds it.
Two specs still say where it would go: `11` §5 puts it in the footer of a shared sheet, and `12` §4
puts it on an About page. `02` §6 explains in plain words what it is. It is a short fixed
paragraph that Chaosium's fan policy asks for, and the project's own rules say it is required
before the app is hosted for other people. The prototype already shows one. It will need a home
in the real app at about feature 2.

---

## 4. What was checked, and what was not

**Checked**

- **The tables.** The SQL in all eight feature specs was loaded into a throwaway Postgres 16
  database, on top of the three existing migrations, and loaded without error. Then 46 cases
  were tried against it: inserts each spec says must be refused or must be allowed. All 46
  behaved as the specs say. The database was a temporary container, removed afterwards.
- **The story format.** A throwaway script read the example story in `03` by that document's own
  rules and produced the same diagram text that is printed there, line for line, with no errors
  or warnings. A second script, written from the rules alone, ran the 55 behaviours that `03`
  lists or implies, and all held. Writing it exposed five places where the rules did not say
  what to do, and `03` §3.1 and §7 now say. Both scripts are scratch files outside the repo.
- **The rules.** Formulas and thresholds were taken from the research docs in `docs/context/`.
  Afterwards the rules and the test list in `06`, `07`, `08`, `09` and `10` were each compared
  with the edge-case section of the matching research doc. I found no threshold or formula that
  disagreed. The comparison added cases the specs had missed, such as the Sanity reward for
  reaching 90 being given only once per skill. Where the research docs disagree, the spec says so
  and an open question records it. In 147 two docs disagree with each other. In 149 one doc's
  prose disagrees with its own formula. The research docs themselves were not checked against
  the rulebook.
- **The arithmetic.** A throwaway script wrote the pure rules as small functions: the same-origin
  check in `04`, grading a roll and the Luck options in `07`, damage in `06`, the loss function
  and the amount parser in `08`, marks, improvement and award limits in `09`, and the chase
  arithmetic in `10`. It then ran 90 cases: most of the pure cases from each spec's test list, the
  worked examples, and a few of my own. Some are as simple as a cap on a number. Every one held.
  I compared the script with the rules text afterwards. This shows that each spec's rules and
  its test list agree. It tests no Rust, because none of this is written yet.
- **The existing code.** `14-code-map.md` was written from the source in `backend/`. That reading
  found that an earlier draft of `09` contradicted an existing test, and `09` was changed.
- **The names.** `13-names-and-routes.md` was built by listing every route and name in the specs.
  That found two clashes, both fixed. A last comparison by script matched the two lists route for
  route. The only differences are the health route, which no spec restates, and the three
  content routes, which `04` writes as one line.
- **Three security choices in `04`.** They were compared with the public OWASP cheat sheets. The
  password hashing settings and the session token size agree with them. My rule for requests
  from other sites did not: it let through a request that carried no origin header, and the
  guidance says to refuse it. `04` §4 is corrected, and now also gives a new session token at
  sign-in.

**Not checked**

- **Nothing was compiled or run as a server.** These are designs. The handlers do not exist.
- **The diagram in `03` was not drawn by Mermaid.** Its text is consistent, and the forms it uses
  are the ones Mermaid's documentation shows. Open the file in VS Code's Markdown preview or on
  GitHub to see it drawn. The documentation of both says they draw Mermaid blocks.
- **Crate versions** were read from `Cargo.lock` and the local crate sources, not built against.
  Two crates would be new. `argon2` was read in the local Cargo cache. `axum-extra`, and the
  manifest of the `cookie` crate it brings in, were read on GitHub.
- **Nothing was tried on a phone.** The note on keeping the screen awake in `06` §8 comes from
  MDN's compatibility data.
- **`04` has had no security review** beyond the three choices above and a comparison of its
  cookie and session rules with part of the OWASP page on sessions. That comparison found five
  places where `04` departs from the page, and `04` §4 lists them as choices. The spec should get a
  proper review before the app can be reached from outside your home network.

---

## 5. What changed outside `docs/design/`

This section covers the design docs only. The play table slice changed and added more files, and
`15-play-table-slice.md` §6 lists them. It also added open questions 152 to 155, about the story
format, and the count in `CLAUDE.md` is now 155.

Two existing files were edited for the design docs. Nothing is committed.

- `docs/context/90-backend-implications.md`: open questions 128 to 151 were added at the end of
  §E, in two new subsections.
- `CLAUDE.md`: the count of open questions in the repo map went from 127 to 151. No other line
  changed.

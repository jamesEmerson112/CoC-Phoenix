# 04 · Handoff: where the design work stands

Written 2026-11-14 before moving to a different computer. Everything below that lives in git or on
claude.ai follows you; the "only on the old computer" section does not.

## In git

| What | Where | State |
|---|---|---|
| Signup backend | `backend/` | On `main` |
| Browser prototype of the wizard | `prototype/` | On `main` (PR #1, merged) |
| Style references and credits | `docs/design/02-style-references.md` | PR #2, open |
| Chosen style: 1-bit with blood | `docs/design/03-style-directions.md` | PR #2, open |
| This handoff | `docs/design/04-handoff.md` | Branch `claude/lucid-shtern-837d2f` |

- PR #2: https://github.com/jamesEmerson112/CoC-Phoenix/pull/2. Merge it to get the style docs
  and this file onto `main`.
- Two leftover branches on GitHub can be deleted once PR #2 is merged:
  `claude/dazzling-archimedes-k0rm8s` (the original prototype commit, superseded by PR #1) and
  `claude/lucid-shtern-837d2f` (the branch for PRs #1 and #2).

## On claude.ai (opens from any computer, same account)

- **Style studies canvas:** https://claude.ai/artifact/GsNjWE4GdiPHb7Rb1HDLLV. It holds the step 6
  sheet in seven styles and wizard steps 1–5 in the chosen style (press Play on Step 1 to click
  through). It is private until shared from its Share menu.
- The canvas's `Art` artboard holds the art generator: dithering, palettes, blood splatter and the
  investigator silhouette. It's the reference implementation for the art pipeline in `03`.
- The two 1-bit Hokusai images are stored as assets inside the canvas.

## Only on the old computer (not in git)

- **`docs/design/references/`** (about 1.6 MB, gitignored on purpose because the images are other
  people's copyright):
  - `_contact.html`: the contact sheet of references (hover to enlarge).
  - `_sections.json`: all 143 collected items with links and credits.
  - `_scripts/`: the scripts that collected them, built the contact sheet, dithered the prints
    and checked which BLAME! covers are black and white.
  - `_ours/`: our 1-bit versions of the two public-domain prints.
  - `_harness.html`: a scratch page used to develop the art generator.
- **`.claude/launch.json`**: two local preview servers (port 8765 for the built prototype, 8766 for
  the references folder). It holds paths specific to the old computer.

To keep any of this, copy `docs/design/references/` across by hand. Without it, every credit and
source link is still in `02-style-references.md`, and the art generator is on the canvas.

## Picking up on the new computer

- **Run the prototype:** `./prototype/build.sh`, then open `prototype/web/dist/index.html`. It
  needs Rust with the `wasm32-unknown-unknown` target (the script adds it) and `python3`.
- **Run the backend:** see `backend/README.md` (Docker Postgres, then `cargo run`).

## Open items

- **Prototype bug:** the Name and Pronouns fields share one 250 ms save timer
  (`prototype/web/index.template.html`, around lines 698–704). Typing in Pronouns within 250 ms of
  the last Name keystroke cancels the name save. Fix: one timer per field.
- **Prototype styling:** it still uses its original slate-and-teal colours. Switching to the
  1-bit-with-blood palette is a value change on the variables mapped in `03`.
- **Animated background idea:** a small looping GIF behind the wizard (rain on a window, dither
  shimmer, spreading blood), made by us. It needs a still frame for reduced-motion settings,
  no flashing faster than 3 times a second, and integer scaling with `image-rendering: pixelated`.
- **Style questions** still open in `03`: a dark variant, whether to keep the Japanese labels,
  which public-domain art goes on which step, and small-text legibility on Android.
- **Before hosting** (from `CLAUDE.md`): the fan-policy notice still needs to be shown in the real
  app, and the backend has no auth yet.

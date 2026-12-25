# Shareable Sheet — Design Spec (draft)

**Status:** draft for review, 2026-12-24. Nothing here is built. This is feature A in
`02-feature-roadmap.md`. It needs `04-accounts-and-ownership.md` and nothing else, so it can be
built at any point after that.

A player wants to show their investigator to someone: a friend, the Keeper before the campaign
exists, themselves on another device. The owner makes a link, and anyone with the link sees a
read-only sheet. The same page prints cleanly.

---

## 1. Goals and limits

**Goals**

- One tap makes a link. Opening it needs no account.
- The owner can turn the link off, and it stops working at once.
- The page prints on one or two sheets of paper in our own layout.

**Left out**

- Editing through a link. A link only ever reads.
- Sharing with named people. A link is for whoever holds it.
- Export to other tools' formats, such as the files other character generators use (open
  question 111).
- PDF generation on the server. The browser's own "print to PDF" does this for free.

---

## 2. Data

```sql
CREATE TABLE share_links (
    id           UUID PRIMARY KEY,
    character_id UUID        NOT NULL REFERENCES characters (id),
    -- SHA-256 of the token in the link. The token itself is never stored.
    token_hash   BYTEA       NOT NULL UNIQUE,
    created_by   UUID        NOT NULL REFERENCES users (id),
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at   TIMESTAMPTZ,
    -- Whether the page shows current HP, Sanity and Luck, or only the sheet as created.
    include_live BOOLEAN     NOT NULL DEFAULT FALSE
);

CREATE INDEX share_links_character_idx ON share_links (character_id);
```

**The token** is made and stored the same way as a session token
(`04-accounts-and-ownership.md` §4): 32 random bytes in the link, a hash in the database. The
link is the only copy of the token. If the owner loses it, they make a new one.

An investigator can have several links at once, so that one can be turned off without breaking
the others.

---

## 3. What the page shows

| Shown | Not shown |
|---|---|
| Name, pronouns, age, career and hobbies | The owner's username |
| Characteristics, with half and fifth values | Which campaign the investigator is in |
| Skills, with half and fifth values | Insanity conditions, phobias and manias |
| Maximum HP, MP, starting Sanity and Luck | Roll history and the event log |
| Damage bonus, Build, MOV | Improvement marks |
| Credit Rating and what it means for cash | |
| Current HP, MP, Sanity and Luck, if `include_live` is on | |

The link is public to whoever holds it, so the page leaves out anything about the account, the
campaign and the investigator's mental state. `include_live` is off by default for the same
reason: a player may not want a stranger to see how close to the edge their investigator is.

Only a **finalized** investigator can be shared. A draft changes under the reader.

**Backstory** is not on the page yet because it is not on the sheet yet. The frozen sheet has no
backstory field today, and the fate tables behind it are still a placeholder
(`prototype/README.md`). When the sheet gains one, the shared page shows it.

---

## 4. Endpoints

| Method and path | Who | What it does |
|---|---|---|
| `POST /characters/:id/share-links` | owner, registered | Body `includeLive?`. Answers with the link. This is the only time the token is sent. |
| `GET /characters/:id/share-links` | owner | The investigator's links: id, when made, whether revoked. Never the token. |
| `DELETE /characters/:id/share-links/:linkId` | owner | Sets `revoked_at`. |
| `GET /shared/:token` | anyone | The read-only sheet. |

`GET /shared/:token` answers 404 for a token that does not exist and for one that was revoked.
The two cases must look the same.

This route is the one place a request reads an investigator with no session at all. It should
load the investigator **through the link row**, in one query that joins the two tables, so that
there is no code path where a token check and a sheet read can come apart.

**Guessing.** A token is 32 random bytes, so guessing one is not practical. A limit on requests
per address to `/shared/` is still worth having, to keep a misbehaving script from hammering the
database.

**Search engines.** The page should tell search engines not to index it, with a `noindex` header
or tag. A link pasted into a public forum should not turn into a search result for the
investigator's name.

**The token in the address.** The token is part of the page's address, so the page should send
`Referrer-Policy: no-referrer`. Without it, following a link from the shared page to another
site can hand that site the address, token included.

---

## 5. Printing

The same page serves the screen and the printer. A print stylesheet hides the navigation and
lays the sheet out for paper.

- **Paper size.** It must fit both A4 and US Letter. Leaving the page size to the browser and
  designing to the narrower and shorter of the two handles both.
- **Page breaks.** A skill list should not split a row across pages. Backstory, once it exists,
  can go on a second sheet.
- **Black and white.** Many home printers are. Nothing on the page should depend on colour.
- **Blank boxes.** A printed sheet is used with a pencil. Current HP, Sanity, Luck and MP should
  print as empty boxes beside their maximums, and each skill should print with an empty tick box.

**The layout must be our own.** The official character sheet's arrangement, typefaces and
ornament are Chaosium's trade dress, and the fan policy does not allow imitating them
(`21-licensing-and-ip.md` §2). The sheet should be designed from the content up, in Style A
(`02-feature-roadmap.md` §5.2), and not from memory of the official one.

The fan-policy notice belongs in the footer of the shared page and of the printout, since both
are things other people will see (`02-feature-roadmap.md` §6).

---

## 6. Behaviours to test

- A guest cannot create a link. A registered owner can.
- A user cannot create, list or revoke links for another user's investigator.
- A draft cannot be shared.
- The link opens the sheet with no session.
- A revoked link answers 404, and its response is the same as for a token that never existed.
- Revoking one link leaves the investigator's other links working.
- The shared page's data contains no username, no campaign, no conditions and no events.
- With `include_live` off, the data contains no current values.
- Listing links never returns a token.

---

## 7. Order of work

1. The table, creating a link, and `GET /shared/:token` returning the frozen sheet.
2. Listing and revoking.
3. The print stylesheet.
4. `include_live`, once `06-live-sheet-and-play-state.md` exists.

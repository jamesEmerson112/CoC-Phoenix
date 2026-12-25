# Accounts and Ownership — Design Spec (draft)

**Status:** draft for review, 2026-12-24. Nothing here is built. This is feature 1 in
`02-feature-roadmap.md`.

Today any client can read, change or finalize any investigator if it knows the UUID. This spec
closes that. It says who a request comes from, who owns an investigator, and what the five
existing character routes must check.

It assumes the answer to open question 128 is "a username and a password". If that answer
changes, most of this spec changes with it: §2, §4, and §6 to §8. The ownership rule in §5
stands either way.

---

## 1. Goals and limits

**Goals**

- Every investigator has exactly one owner, from the moment it is created.
- Only the owner can read or change an investigator. Campaign Keepers get read access later,
  in `05-campaign-room.md`.
- A new player can still build an investigator before choosing a password, so the two-minute
  promise in `01-signup-wizard-spec.md` holds.
- No email address is stored. The app needs no mail provider and holds less personal data.

**Left out on purpose**

- Sign-in through Google or any other outside provider.
- Password reset by email. §8 gives the replacement.
- Two-factor sign-in.
- Global roles such as "admin". Keeper and Player are roles inside a campaign, not on the account.

---

## 2. The model in one page

There are two kinds of account, held in one table.

A **guest** is created silently the first time a browser makes an investigator. It has no
username and no password. It exists so that the investigator has an owner straight away. The
browser holds a session cookie for it, and that cookie is the only way back in.

A **registered** account has a username and a password. A guest becomes registered by choosing
both. The row stays the same, so every investigator the guest made is still theirs.

So there is no special case in which a draft has no owner until finalize.
`characters.owner_id` is never empty for a new row.

**What a guest may do.** Build, roll, and finalize an investigator. See their own investigators.

**What needs a registered account.** Joining or creating a campaign, and creating a share link.
The wizard's last step should ask the guest to pick a username and password, and say plainly
why: without it the investigator lives only in this browser.

**Guests pile up.** Every visit that makes an investigator and never registers leaves a guest
row and its drafts behind. A clean-up that removes guests unused for some months is worth
adding before strangers can reach the app. It is not designed here.

---

## 3. Data

```sql
CREATE TABLE users (
    id            UUID PRIMARY KEY,
    -- NULL for a guest. Shown to other people at the table.
    username      TEXT,
    -- NULL for a guest. An Argon2id hash in PHC string form.
    password_hash TEXT,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- A guest has neither a name nor a password; a registered account has both.
    CONSTRAINT users_guest_or_registered CHECK (
        (username IS NULL AND password_hash IS NULL)
        OR (username IS NOT NULL AND password_hash IS NOT NULL)
    )
);

-- "Ada" and "ada" are the same person.
CREATE UNIQUE INDEX users_username_key ON users (lower(username));

CREATE TABLE sessions (
    id           UUID PRIMARY KEY,
    user_id      UUID        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- SHA-256 of the cookie value. The value itself is never stored.
    token_hash   BYTEA       NOT NULL UNIQUE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at   TIMESTAMPTZ NOT NULL
);

CREATE INDEX sessions_user_idx ON sessions (user_id);

ALTER TABLE characters
    ADD CONSTRAINT characters_owner_fk FOREIGN KEY (owner_id) REFERENCES users (id);
```

`characters.owner_id` stays nullable in this migration. Rows made before accounts existed have no
owner, and under the rule in §5 nobody can reach them. They are development data. A later
migration can remove them and make the column `NOT NULL`.

The foreign key has no `ON DELETE CASCADE`. Deleting an account should be a deliberate operation
that decides what happens to its investigators, not a side effect.

---

## 4. Sessions

**The token.** 32 bytes from the operating system's random source, written as URL-safe base64.
`rand` is already a dependency. The token goes to the browser in a cookie. The database stores
only its SHA-256 hash, so a leaked database does not hand out working sessions. A fast hash is
right here because the token is already long and random. The slow hash is for passwords.

**A new token whenever the account behind it changes.** Registering as a guest and signing in
both replace the token (§6). A token handed out before sign-in must not become a signed-in
token, because someone who planted it in the browser beforehand would then hold a signed-in
session. The OWASP Session Management Cheat Sheet calls for this.

**The cookie.**

| Attribute | Value | Why |
|---|---|---|
| Name | `phoenix_session` | |
| `HttpOnly` | yes | Page scripts cannot read it. |
| `SameSite` | `Lax` | Other sites cannot make the browser send it with a POST. |
| `Secure` | yes when served over HTTPS | See the note below. |
| `Path` | `/` | |
| `Domain` | not set | The browser sends the cookie back only to the host that set it. |
| `Max-Age` | 30 days | Renewed on use, so an active player is never signed out mid-campaign. |

`Secure` cookies are not sent over plain HTTP. Phones testing against a laptop on home Wi-Fi at
an address like `http://192.168.1.20:8080` would never stay signed in. The setting therefore
needs a configuration switch, on by default and turned off for that kind of local test.

**Renewal.** When a request arrives with a session that has less than half its life left, push
`expires_at` forward and send the cookie again. Updating `last_seen_at` on every request is a
write per request, so do it at most once a minute per session.

**Expiry.** A session past `expires_at` is treated as absent. A small clean-up at boot can delete
expired rows.

**Where this departs from the OWASP Session Management Cheat Sheet.** I compared the cookie and
the session life with that page as it read on 2026-12-24. I read its sections on the cookie's
name, the cookie attributes, session expiry and sign-out, and not the rest of the page.
`HttpOnly`, an explicit `SameSite`, `Secure`, no `Domain` attribute and deleting the session row
at sign-out all agree with it. Five things do not, and each is a choice you can reverse.

- **No absolute time limit.** The page says every session should end after a fixed time however
  active it is. Here a session that keeps being used is renewed without end, so that nobody is
  signed out in the middle of a campaign. If you want the limit, `created_at` is already in the
  table and the check is one comparison.
- **`Lax`, where the page prefers `Strict`.** With `Strict` a player who follows a link to the
  app from another website, such as a chat open in the browser, arrives signed out on that first
  page. The same-origin check below is what protects the requests that change anything.
- **No `__Host-` prefix on the cookie name.** The page recommends it. A browser accepts that
  prefix only on a `Secure` cookie, so it cannot be combined with the plain HTTP testing
  described above. It can be added once the app is only ever served over HTTPS.
- **The cookie's name.** The page recommends a name that says nothing about the application,
  such as `id`. `phoenix_session` names the project.
- **No caching headers.** The page asks for `Cache-Control: no-store` on responses that carry
  private data, and for a `Clear-Site-Data` header at sign-out. This spec sets neither. It
  matters most on a shared computer, and less on a player's own phone.

**Requests from other sites.** Two things stop another site from acting as a signed-in player.

1. `SameSite=Lax` on the cookie.
2. A same-origin check on every request that is not a GET, HEAD or OPTIONS. It belongs in one
   layer in front of the whole router, so that no handler can forget it. That also puts it in
   front of sign-in and register, which run before any session exists and can be attacked in
   their own way.

**The check, in order.** It follows the OWASP Cross-Site Request Forgery Prevention Cheat Sheet
as it read on 2026-12-24. The allowed origins are a new configuration value. Normally it holds
one origin, the address the app is served from.

1. If the request has a `Sec-Fetch-Site` header saying `same-origin`, allow it. If it says
   `cross-site`, refuse it. Current browsers send this header to HTTPS sites and to
   `localhost`, and a page script cannot set it.
2. Otherwise, if there is an `Origin` header, allow the request only when the value is exactly
   one of the allowed origins. `Origin: null` is refused.
3. Otherwise, if there is a `Referer` header, allow the request only when its origin is one of
   the allowed origins.
4. Otherwise refuse.

Step 4 is the one that is easy to get wrong. A missing header is not evidence that a request
came from the app's own pages. An earlier draft of this spec let such requests through, and the
OWASP guidance says to refuse them. The cost is small: curl and the in-process router tests
must send an `Origin` header, and one test helper can add it.

Compare whole origins, never prefixes. `https://phoenix.example` must not match
`https://phoenix.example.attacker.test`.

Step 2 also covers a phone on home Wi-Fi reaching `http://192.168.1.20:8080`. A browser sends no
`Sec-Fetch-Site` header to a plain HTTP address like that, but it still sends `Origin` on a
POST. That address has to be in the allowed list for the test.

The JSON body is not a defence to rely on. `AppJson` does reject other content types, which a
plain HTML form cannot get past. But `POST /characters` and `POST /characters/:id/finalize` take
no body today, and many routes in the later specs take none either: sign-out, archive, void,
next round.

**CORS.** `CorsLayer::permissive()` goes. If the front end is served from the same origin as the
API, which is the simplest arrangement, no CORS layer is needed at all. If they are on different
origins during development, allow exactly that one origin with credentials, and add it to the
allowed origins of the check above.

"Different origins" in development can only mean the same host name on another port, such as
a front end on `localhost:8081` and the API on `localhost:8080`. A browser counts those as the
same site, so it sends the cookie, and step 1 of the check passes the request on to step 2. A
front end on `127.0.0.1` against an API on `localhost` is a different site. The browser does
not send the cookie and step 1 refuses the request, so that arrangement does not work.

---

## 5. Who may do what

One rule covers every character route: **the caller must be the owner.**

| Route | Before | After |
|---|---|---|
| `POST /characters` | anyone | Anyone. If the request has no session, create a guest and a session first, then create the investigator owned by that guest. |
| `GET /characters` | did not exist | New. Lists the caller's investigators. Needs a session. |
| `GET /characters/:id` | anyone | Owner only. |
| `PATCH /characters/:id` | anyone | Owner only. |
| `POST /characters/:id/roll` | anyone | Owner only. |
| `POST /characters/:id/finalize` | anyone | Owner only. |
| `GET /content/*` | anyone | Anyone. Content is not private. |

**No session** on an owner-only route answers 401 with the code `unauthorized`.

**Wrong owner** answers 404, the same as an id that does not exist. Answering 403 would tell a
stranger that the id is real.

The ownership check belongs in the database query that loads the row, not after it. Loading with
`WHERE id = $1 AND owner_id = $2` means a handler cannot forget the check, and the existing
`FOR UPDATE` paths in `db.rs` keep working unchanged apart from the extra condition.

---

## 6. Endpoints

All bodies are JSON in the project's existing style: camelCase fields, unknown fields rejected,
errors in the `{"error": {"code", "message", "details"}}` envelope.

### `POST /auth/register`

Body: `{ "username": "...", "password": "..." }`.

- With a guest session: the guest row gains the username and password hash. The player stays
  signed in, with a new token: the old session row is deleted, a new one is made, and the
  cookie is sent again. Answers 200.
- With no session: a new registered account and a session are created. Answers 201.
- With a registered session: answers 409. Sign out first.
- Username taken: 409 with the code `username_taken`.
- Username or password breaks the rules in §7: 400 with one detail line per problem.

### `POST /auth/login`

Body: `{ "username": "...", "password": "..." }`.

- Success: a new session for that account, with a new token. A session the request arrived
  with is deleted. Answers 200 with the same body as `/auth/me`.
- Failure: 401 with the code `invalid_credentials` and one message for both "no such user" and
  "wrong password". The response must not reveal which it was.
- **If the request carried a guest session:** move that guest's investigators to the account that
  just signed in, then delete the guest. This is the case of a returning player who started a new
  investigator before remembering to sign in. Do the move and the delete in one transaction.

### `POST /auth/logout`

Deletes the session row and clears the cookie. Answers 204 whether or not a session existed.

### `GET /auth/me`

Answers `{ "id": "...", "username": "ada" | null, "isGuest": true | false }`, or 401.

---

## 7. Usernames and passwords

**Username.** 3 to 24 characters. Letters, digits, hyphen and underscore. Compared without
regard to case, displayed as typed. It is what other players see at the table, so it is a
handle, not a real name.

**Password.** At least 10 characters and at most 128. No rules about digits or symbols, because
length does more for strength than character classes do. The upper limit stops someone from
sending a megabyte of text to be hashed.

**Hashing.** Argon2id through the `argon2` crate, storing the PHC string, which carries its own
salt and parameters. The crate's default parameters are the starting point. In version 0.5.3,
read from the crate's source, they are 19 MiB of memory, 2 passes and 1 lane. That is the
minimum the OWASP Password Storage Cheat Sheet gives for Argon2id, as it read on 2026-12-24.

Version 0.5 of the crate fits the `rust-version = "1.75"` that `backend/Cargo.toml` declares.
Version 0.6 asks for Rust 1.85, so choosing it means raising that line.

Hashing is deliberately slow and uses real CPU time. Inside an async handler it must run on the
blocking thread pool (`tokio::task::spawn_blocking`), or one sign-in stalls every other request
on that worker thread.

**Sign-in attempts.** Guessing has to be slowed down. The smallest thing that works is a
per-username counter: after five failures in a row, refuse further attempts for that username
for a short, growing interval. Keep the counter in memory for the first version. It resets when
the server restarts, which is acceptable for one table of friends.

A counter per username has a known cost: anyone who knows a username can lock its owner out for
a while by guessing badly on purpose. Among friends that is a prank. For a wider audience the
counter should be per username and address together.

To avoid revealing which usernames exist through timing, verify against a fixed dummy hash when
the username is not found, so both paths take the same time.

---

## 8. A forgotten password

With no email address there is no reset link. For one group, the person who runs the server can
fix it: a small command-line program, next to the existing `gen-seed` binary, that sets a new
temporary password for a username. The player signs in with it and changes it.

That needs one more endpoint, `POST /auth/password`, which takes the current and the new
password and ends every other session for the account.

If the app ever has players the operator does not know personally, this stops being good enough
and email or recovery codes have to come back into the design.

---

## 9. Where it goes in the code

This matches how the backend is already laid out. It is a suggestion about shape, not code.

- **A pure module** for the parts with no I/O: making a token, hashing a token, checking a
  username and a password against §7. It can be unit-tested with no database, like `dice.rs` and
  `allocator.rs`.
- **An extractor** that turns a request into "the current user". `extract.rs` already wraps
  axum's `Json` and `Path` so that failures use the error envelope. A `CurrentUser` extractor
  follows the same pattern: read the cookie, hash it, load the session and user, and fail with
  401 through `AppError`. A handler that names `CurrentUser` as a parameter cannot run without
  a session.
- **A second extractor** for the one route that accepts visitors with no session,
  `POST /characters`. It yields the current user or nothing, and the handler creates the guest.
- **`AppError`** gains an `Unauthorized` variant mapping to 401.
- **`db.rs`** gains the user and session queries, and the character queries gain the owner
  condition from §5.
- **`Config`** gains the allowed origins and the secure-cookie switch.

---

## 10. Behaviours to test

Written as statements the code must satisfy, in the style of `backend/tests/spec_suite/`.

**Pure**

- A token is 32 random bytes and two tokens differ.
- The stored hash of a token is not the token.
- A username of 2 characters, of 25 characters, or containing a space is rejected.
- A password of 9 characters is rejected and one of 10 is accepted.
- A password hash verifies against its password and not against another.

**With a database**

- `POST /characters` with no cookie creates a guest, sets a cookie, and the new row's
  `owner_id` is that guest.
- A second `POST /characters` with that cookie creates no second guest.
- `GET /characters/:id` with another user's session answers 404.
- `PATCH`, `roll` and `finalize` with another user's session answer 404 and change nothing.
- Every owner-only route answers 401 with no cookie.
- Registering with a guest session keeps the user id, and the guest's investigators are still
  listed afterwards.
- Registering a username that differs from an existing one only by case answers 409.
- Signing in with a guest session moves the guest's investigators to the account and removes
  the guest.
- Signing in with a wrong password and with an unknown username give identical responses.
- After sign-out the old cookie answers 401.
- A session past its expiry answers 401.
- A state-changing request whose `Origin` is another site is refused, including one with no
  body such as `POST /characters/:id/finalize`.
- A state-changing request with `Sec-Fetch-Site: cross-site` is refused whatever its `Origin`
  says.
- A state-changing request with no `Origin` and a `Referer` from another site is refused.
- A state-changing request with none of the three headers is refused. So is one with
  `Origin: null`.
- An origin that only starts with an allowed origin is refused.
- A GET with none of the headers is served.
- `POST /auth/login` from another origin is refused.
- After registering as a guest, and after signing in, the token the request arrived with
  answers 401.

---

## 11. Order of work

Each step leaves the backend building and its tests passing.

1. The migration, and the pure module with its unit tests.
2. Sessions and the `CurrentUser` extractor, proven with `GET /auth/me`.
3. Guests: `POST /characters` creates one, and `GET /characters` lists the caller's rows.
4. The owner condition on the four per-character routes. This is the step that closes the hole.
5. Register and sign-in, including the guest merge.
6. Sign-out, the same-origin check, and the end of permissive CORS.
7. Sign-in attempt limiting, the password-change endpoint, and the reset command.

The prototype talks to nothing, so it is unaffected. The spec suite in `backend/tests/spec_suite/`
tests the pure rules modules and is unaffected too. `backend/tests/db_lifecycle.rs` calls the
`db` functions directly, so it has to create a user and pass an owner once those functions take
one.

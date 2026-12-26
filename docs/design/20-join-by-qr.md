# Join by QR code

Built 2026-12-25. The Keeper's screen shows a QR code that a phone's camera can read, so a
player does not have to type the address and the join code.

## What it does

The menu bar has a JOIN QR button. It opens a panel with the code, the phone address, the join
code, and a line that says to point a phone's camera at it. Escape or CLOSE closes the panel.

The code holds `http://<address>:<port>/play?code=<JOINCODE>`. The server makes the address from
the same computer address the menu bar uses, and takes the port from the `Host` header of the
Keeper's request.

The phone view reads `?code=`, removes it from the address bar, fills in the join code and looks
the campaign up. A phone that already remembers an investigator goes to that investigator's
sheet and ignores the code, even when the code is for another campaign. To switch, the player
uses USE ANOTHER INVESTIGATOR ON THIS PHONE and scans again. If the remembered investigator no
longer exists, the phone lands on an empty join screen and the player scans again.

When the server listens on this computer only, the panel says that phones cannot connect and
shows no code.

## Route

`GET /table/campaigns/:id/join-qr` needs the Keeper's key and returns an SVG
(`image/svg+xml`). It answers 401 without the key and 404 for an unknown campaign. It also
answers on a server that listens on this computer only; the panel is what hides the code then.

The code is drawn ink on paper with a quiet zone, by the `qrcode` crate 0.14.1 with its `svg`
feature only. The pure functions are in `backend/src/join_qr.rs`.

## Verified

- `cargo test` passes 212 tests, the 209 earlier ones and three new ones.
- `node --check` passes on `keeper.js` and `play.js`.
- With `curl`: status 200 with the key on `127.0.0.1` and on `0.0.0.0`, 401 without it, 404 for
  an unknown campaign.
- The SVG served in each of those two modes is identical to the one drawn for the expected
  address.

## Not verified

- No phone camera has read the code. On 2026-12-26 a QR decoder on the same computer read the
  served code as `http://127.0.0.1:8090/play?code=` followed by the join code.
- The `?code=` join was tried in a browser on 2026-12-26 and worked. The panel was seen only
  on a server that listens on this computer only, where it shows its explanation and no code.

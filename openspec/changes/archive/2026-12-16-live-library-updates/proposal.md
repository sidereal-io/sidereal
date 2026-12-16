<!-- Plain language: Lead with the problem and resulting behavior. Give a reader enough context to decide whether the scope solves that problem. Keep the required headings. -->

## Why

Nova uploads an image and the library shows `Pending` under it. The worker
then carries out the goal, but the library keeps showing `Pending`, and the
preview stays missing, until Nova reloads the list. The events socket from
#388 is already open in every signed-in tab and carries only a heartbeat, so
it can tell the library what changed.

## What Changes

- The server sends a message on every open events socket (D7) when an
  upload reports a new original (D3, D4), each time the worker sets a goal
  to `running`, and each time a goal's task returns (D9). The start step
  sends none (D5).
- Each message carries the Asset's whole entry, with the same fields as
  `GET /api/assets` gives (D10). The server passes messages to the sockets
  inside its own process (D2).
- A socket that cannot be given every message is closed with code 1011.
  When the close frame cannot be sent within 5 seconds, the connection
  ends without it. Each session check on the socket is held to 5 seconds,
  and each send to the next 30-second check, and both to the silence
  deadline: a check still waiting then closes the socket with 1011, and a
  send still waiting ends the connection with no close frame. The page then reconnects, as it already does after such a
  close.
- Each socket subscribes to messages before the server answers 101, so a
  change made just as the socket opens is not lost. The socket checks its
  session before each message and sends the message only when the check
  finds the session live, so a revoked session's socket closes with 1008
  at its next message.
- The heartbeat requirement no longer says the heartbeat is the only
  message the socket sends (D1).
- The library adds a card for a new Asset at the end of the list (D6), and
  replaces a card when its Asset changes, so the state word and the preview
  change without a reload. The library no longer keeps the state "as of the
  list's last load".
- The library loads the whole list again each time the socket opens again,
  so it catches up on anything it missed while the socket was down (D12).
  It shows no indicator while the socket is down (D11).
- The asset page does not update from messages. It shows the current state
  each time it is opened (D8).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `instance-access`: the socket's heartbeat requirement allows the library's
  messages; the socket subscribes before its 101, checks its session before
  each message, and closes with 1011 when it misses a message.
- `asset-library`: a new original's entry is sent on the events socket,
  with the message's form.
- `processing-goals`: the worker sends the Asset's entry when it claims a
  goal and each time the goal's task returns; the start step sends
  nothing.
- `image-upload`: the Library updates its cards from the socket's messages,
  and loads the list again when the socket opens again. A message never
  takes an image's state or preview backwards. The requirement
  "The Library shows each image's processing state" changes, because the
  state no longer waits for the next list load.

## Impact

- Server: `server/crates/server/src/access/events.rs` (the socket's loop
  sends messages), `server/crates/server/src/assets.rs` (the upload sends a
  message for a new original), `server/crates/server/src/processing.rs`
  (the worker sends a message after each state it sets), and the wiring in
  `server/crates/server/src/lib.rs`, where `Tuning` gains a gate that lets
  a test decide when each socket's task starts. `core`, `plugin-abi` and the packs do
  not change.
- Web: `web/src/eventsSocket.ts` (passes messages and each opening to the
  signed-in view), `web/src/Access.tsx` (keys the socket and its feed on
  the signed-in view, not the username, and lets a socket sign out only
  its own view), `web/src/SignedIn.tsx` and
  `web/src/Library.tsx` (applies messages, loads the list again on each
  opening). `web/src/AssetPage.tsx` does not change.
- API: `GET /api/events` sends a new kind of text message. No HTTP route
  changes. No new dependency, table or setting.
- Tests: `server/crates/server/tests/events.rs`, the server's Asset and
  worker tests, and the web unit tests for the socket, `Access` and the
  Library.

<!-- Plain language: Each task must make sense to an agent and reviewer without the planning conversation. Name an observable outcome, its location when needed, and how to verify it. Preserve checkbox syntax and tags. -->

Run each verify command through the deli, as written: it waits for a free
slot so parallel agents do not overload the machine. Run the cargo commands
from `server/` and the pnpm commands from `web/`. design.md names the files
and functions each task touches.

Before the server tests, start the PostgreSQL fixture and point the tests at
it, from the repo root, as `CONTRIBUTING.md` says:

```bash
mise run db-up
export TEST_DATABASE_URL=$(mise run db-test-url)
```

## 1. The Announcer contract

- [ ] 1.1 [medium] Add the `Announcer` in `server/crates/server/src/announce.rs`, owned by `Library` and returned by `Library::announcer()` (design.md decisions 1 and 2): a 256-slot broadcast of `Notice::Asset(text)` and `Notice::Lost`, a public `send(Notice)`, and `announce`, which reads the Asset under one lock, sends `{"type":"asset","asset":<entry>}` built with `assets::entry`, and on a failed or empty read logs `the Asset message for asset <id> could not be built: <error>` and sends `Lost`. Its unit tests show that two announces racing for one Asset send in the order of their reads, and that a failed read sends `Lost` and logs the line (verify: deli -- cargo test -p sidereal-server announce)

## 2. The server sends Asset messages [depends-on: 1]

- [ ] 2.1 [complex] Make the events route handler `open` subscribe to the `Announcer` before it answers 101 and move the receiver into the socket's task; make the task check the session before each `Notice::Asset`, closing with 1008 when the session is gone and 1011 when PostgreSQL cannot be read, then send it as a text message held to the silence deadline; close with 1011 on `Notice::Lost` or `RecvError::Lagged`; and hold the close frame's send in `close` to `CLOSING_GRACE`, dropping the connection when it does not finish in time (design.md decisions 1 and 5). The route state becomes `(Database, EventTiming, Announcer)`. Tests in `server/crates/server/tests/events.rs`, each on the test's single-thread runtime: (a) right after the client's handshake returns, the test sends one `Notice::Asset` with `send`, with no await in between, and the client receives it (instance-access "A message sent at once after the 101"); (b) the test deletes the session row, then uploads `nebula.png` through another session, and the socket closes with 1008 with no Asset message received (instance-access "A revoked session gets no Asset message"); (c) the test sends 300 `Notice::Asset` notices in a row with `send`, with no await in between, and that socket closes with 1011, while a socket opened afterwards stays open and receives the next notice (instance-access "A socket that falls behind"); (d) an idle library sends only heartbeats (instance-access "The socket carries a heartbeat") (verify: deli -- cargo test -p sidereal-server --test events)
- [ ] 2.2 [medium] Send the new original's Asset message from `assets::save` after ingest commits a new Asset and before the worker wakes, and send none for a 409, a 415 or a failed upload (asset-library "A new original is announced on the events socket", "An Asset message carries the Asset's list entry" and "Every open socket gets each Asset message in read order"). Tests in `server/crates/server/tests/events.rs`, over a served app with managed storage, include one where a second connection sends the upload and closes before the answer, and the socket still receives the message within 5 seconds (asset-library "The client that uploads goes away") (verify: deli -- cargo test -p sidereal-server --test events)
- [ ] 2.3 [medium] Send the Asset message from the worker loop in `processing::start` after each claim and after every return from the goal's task, whatever state it returns, and none when the task panicked or was aborted, and none from the start step (processing-goals "The worker announces each state it sets", design.md decision 3). Tests in `server/crates/server/tests/events.rs` use a test Operator that waits for the test's release, through `Library::with_registry` and `Library::with_goal_operators`. One test adds a trigger that refuses every update of `processing_goals` to a state other than `running`, as `server/crates/server/tests/assets.rs` refuses updates of `operation_runs`, and checks that the last message for `m42.tif` has `processing` `running` and a `preview_url` (processing-goals "The final state cannot be recorded") (verify: deli -- cargo test -p sidereal-server --test events)
- [ ] 2.4 [medium] Close every open socket with 1011, and log the line that names the Asset's id, when PostgreSQL refuses the read of an Asset's entry for a message (instance-access "A socket that misses an Asset message closes with 1011", read scenario). Test in `server/crates/server/tests/events.rs` (verify: deli -- cargo test -p sidereal-server --test events)

## 3. The Library updates from messages

- [ ] 3.1 [medium] Give `watchSession` in `web/src/eventsSocket.ts` a feed argument with `opened()`, called on each socket's `onopen`, and `message(data)`, called on each message after the silence timer restarts. Add `onopen` and an `open()` method to `web/src/testing/fakeWebSocket.ts` so a test can play the opening. Tests in `web/src/eventsSocket.test.ts` (verify: deli -- pnpm test -- eventsSocket)
- [ ] 3.2 [medium] Add `createLibraryFeed()` in `web/src/libraryFeed.ts`, made once for each signed-in username in `Access`, with the same lifetime as the socket's effect (design.md decision 6), passed to `watchSession` and through `SignedIn` to `Library` only, so the asset page never changes from a message (image-upload "The Library applies each Asset message", asset page scenario). Tests in `web/src/Access.test.tsx` drive the `FakeWebSocket` from its opening to a rendered card: a message after the opening's list load adds the card in the Library, and the asset page does not change. One test makes a second sign-in for the same username mount a new signed-in view while the socket stays open, and checks that the next message on that socket reaches the new view's Library (verify: deli -- pnpm test -- Access)
- [ ] 3.3 [complex] Make `Library` apply each valid Asset message: replace the card with the same id in place, or add it at the end, and show the list's own order after the next load (image-upload "A reload shows the list's order"); keep messages that arrive during a load and apply them in order once the list lands; drop them while the list shows its error; ignore a message that is not JSON, not of type `asset`, or whose entry `toEntry` refuses (image-upload "The Library applies each Asset message", "The Library keeps or ignores the messages it cannot apply" and the modified "The Library shows each image's processing state"). Tests in `web/src/Library.test.tsx` (verify: deli -- pnpm test -- Library)
- [ ] 3.4 [medium] Make `Library` clear its kept messages and load the list again each time the feed reports the socket opened, the first time included, with any pending load giving way, and show no message while the socket is closed (image-upload "The Library loads the list again each time the socket opens"). Tests in `web/src/Library.test.tsx` (verify: deli -- pnpm test -- Library)

## 4. Integration [depends-on: 2, 3]

- [ ] 4.1 [easy] Run the whole gate, and check that every requirement and scenario in this change's four delta specs has at least one black-box test from sections 2 and 3; add any test that is missing (verify: deli -- mise run check)

## Deviations Ledger

<!-- Dated notes on small departures from the plan, written during apply. Stop and ask the user about a large one. -->

<!-- Plain language: Each task must make sense to an agent and reviewer without the planning conversation. Name an observable outcome, its location when needed, and how to verify it. Preserve checkbox syntax and tags. -->

Run each verify command through the deli, as written: it waits for a free
slot so parallel agents do not overload the machine. Run the cargo commands
from `server/` and the pnpm commands from `web/`. design.md names the files
and functions each task touches.

## 1. The Announcer contract

- [ ] 1.1 [medium] Add the `Announcer` in `server/crates/server/src/announce.rs`, owned by `Library` (design.md decisions 1 and 2): a 256-slot broadcast of `Notice::Asset(text)` and `Notice::Lost`, and `announce`, which reads the Asset under one lock, sends `{"type":"asset","asset":<entry>}` built with `assets::entry`, and on a failed or empty read logs `the Asset message for asset <id> could not be built: <error>` and sends `Lost`. Its unit tests show that two announces racing for one Asset send in the order of their reads, and that a failed read sends `Lost` and logs the line (verify: deli -- cargo test -p sidereal-server announce)

## 2. The server sends Asset messages [depends-on: 1]

- [ ] 2.1 [complex] Make each events socket subscribe at upgrade and send each `Notice::Asset` as a text message, held to the silence deadline, and close with 1011 on `Notice::Lost` or when it falls more than 256 messages behind, while another socket that keeps up stays open (instance-access "The socket carries a heartbeat" and "A socket that misses an Asset message closes with 1011", lag scenario). The route state becomes `(Database, EventTiming, Announcer)`. Tests in `server/crates/server/tests/events.rs` (verify: deli -- cargo test -p sidereal-server --test events)
- [ ] 2.2 [medium] Send the new original's Asset message from `assets::save` after ingest commits a new Asset and before the worker wakes, and send none for a 409, a 415 or a failed upload (asset-library "A new original is announced on the events socket" and "An Asset message carries the Asset's list entry"). Tests in `server/crates/server/tests/events.rs`, over a served app with managed storage (verify: deli -- cargo test -p sidereal-server --test events)
- [ ] 2.3 [medium] Send the Asset message from the worker loop in `processing::start` after each claim and after each goal task that returns a state other than `Running`, and none from the start step (processing-goals "The worker announces each state it sets"). Tests in `server/crates/server/tests/events.rs` use a test Operator that waits for the test's release, through `Library::with_registry` and `Library::with_goal_operators` (verify: deli -- cargo test -p sidereal-server --test events)
- [ ] 2.4 [medium] Close every open socket with 1011, and log the line that names the Asset's id, when PostgreSQL refuses the read of an Asset's entry for a message (instance-access "A socket that misses an Asset message closes with 1011", read scenario). Test in `server/crates/server/tests/events.rs` (verify: deli -- cargo test -p sidereal-server --test events)

## 3. The Library updates from messages

- [ ] 3.1 [medium] Give `watchSession` in `web/src/eventsSocket.ts` a feed argument with `opened()`, called on each socket's `onopen`, and `message(data)`, called on each message after the silence timer restarts. Add `onopen` and an `open()` method to `web/src/testing/fakeWebSocket.ts` so a test can play the opening. Tests in `web/src/eventsSocket.test.ts` (verify: deli -- pnpm test -- eventsSocket)
- [ ] 3.2 [medium] Add `createLibraryFeed()` in `web/src/libraryFeed.ts`, made once for each signed-in view in `Access`, passed to `watchSession` and through `SignedIn` to `Library` only, so the asset page never changes from a message (image-upload "The Library applies each Asset message", asset page scenario). Tests in `web/src/SignedIn.test.tsx` (verify: deli -- pnpm test -- SignedIn)
- [ ] 3.3 [complex] Make `Library` apply each valid Asset message: replace the card with the same id in place, or add it at the end; keep messages that arrive during a load and apply them in order once the list lands; drop them while the list shows its error; ignore a message that is not JSON, not of type `asset`, or whose entry `toEntry` refuses (image-upload "The Library applies each Asset message" and the modified "The Library shows each image's processing state"). Tests in `web/src/Library.test.tsx` (verify: deli -- pnpm test -- Library)
- [ ] 3.4 [medium] Make `Library` clear its kept messages and load the list again each time the feed reports the socket opened, the first time included, with any pending load giving way, and show no message while the socket is closed (image-upload "The Library loads the list again each time the socket opens"). Tests in `web/src/Library.test.tsx` (verify: deli -- pnpm test -- Library)

## 4. Integration [depends-on: 2, 3]

- [ ] 4.1 [easy] Run the whole gate, and check that every requirement and scenario in this change's four delta specs has at least one black-box test from sections 2 and 3; add any test that is missing (verify: deli -- mise run check)

## Deviations Ledger

<!-- Dated notes on small departures from the plan, written during apply. Stop and ask the user about a large one. -->

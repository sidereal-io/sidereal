<!-- Plain language: Help the next implementer find the approach, understand the choices and act on the plan. Explain necessary technical terms. Put each risk beside its mitigation and each open question beside the decision it affects. -->

## Context

- The events socket lives in `server/crates/server/src/access/events.rs`.
  One task per socket runs a `select!` loop over a heartbeat timer, a
  silence timer and the client's frames. Its route state is
  `(Database, EventTiming)`.
- Goal states change in two places in the server crate, and in no other
  place while the server answers requests:
  - `processing::start` (`server/crates/server/src/processing.rs`) calls
    `goals::claim_next`, which sets a goal `running`, and then runs
    `goals::carry_out` in its own task, which returns the final state, or
    `Running` when it could not record a run or the final state.
  - `assets::save` (`server/crates/server/src/assets.rs`) ingests a first
    upload, which commits the Asset and its `pending` goal, and then wakes
    the worker.
- The start step (`processing::recover`) runs before the router exists, so
  no socket can be open then (D5).
- `Database::asset(id, goal)` in core already reads one Asset's
  `AssetRecord`, and `assets::entry` turns a record into the list's JSON
  entry.
- On the web, `watchSession` (`web/src/eventsSocket.ts`) owns the socket.
  `Access` starts it for the signed-in view. It reads no message content:
  each message only restarts its silence timer. `Library` loads the list on
  mount, after each retry and after each saved upload (`saved`).
- One server process serves each database (ADR-022), so every change and
  every socket are in the same process (D2).

## Goals / Non-Goals

**Goals:**

- One in-process path from the upload and the worker to every open socket.
- Each socket's last message for an Asset shows that Asset's latest state,
  even when the upload and the worker change it at nearly the same time.
- A socket that misses a message is closed, so the page reloads the list,
  rather than showing a stale state with no sign of it.

**Non-Goals:**

- No change to `core`, `plugin-abi`, the packs, or the database schema.
- No message about runs, facets or derived Assets.
- No live updates on the asset page (D8), and no indicator for a closed
  socket (D11).
- No replay of missed messages. A reconnect reloads the list (D12).

## Test Seams

- **Primary test seam:** the server's integration tests over a real TCP
  socket in `server/crates/server/tests/events.rs`. A test opens the
  socket, uploads through the router, and reads the messages the socket
  receives. It needs a served app built with `app_with_library` and
  managed storage, as `server/crates/server/tests/assets.rs` builds one.
- **Test database:** the server tests need the PostgreSQL fixture. Run
  `mise run db-up` and `export TEST_DATABASE_URL=$(mise run db-test-url)`
  first, as `CONTRIBUTING.md` says.
- **Existing seams reused:**
  - `Library::with_registry` and `Library::with_goal_operators`, with a
    test Operator that does not end until the test releases it, for the
    `running` message.
  - The web unit tests with `FakeWebSocket`
    (`web/src/testing/fakeWebSocket.ts`) and stubbed `fetch`, in
    `web/src/eventsSocket.test.ts`, `web/src/Library.test.tsx`,
    `web/src/SignedIn.test.tsx` and `web/src/Access.test.tsx`. `FakeWebSocket` gains an `onopen` handler
    and an `open()` method that the test calls to play the server.

## Scrutiny Tier & Blast Radius

- **Tier:** high. The change adds a message contract to `/api/events`, and
  a new path that carries library data to every open socket.
- **Blast radius:** the server crate's events socket, upload, worker loop
  and router wiring; the web's socket, access, signed-in and Library
  modules. No data boundary changes: no table, column or migration.

## Decisions

### 1. An in-process broadcast channel, owned by the Library

A new module, `server/crates/server/src/announce.rs`, holds an `Announcer`:
a `tokio::sync::broadcast` channel whose items are

```rust
enum Notice {
    /// The serialized Asset message, sent as is.
    Asset(Arc<str>),
    /// A message could not be built: every socket closes with 1011.
    Lost,
}
```

`Library` owns one `Announcer` and hands it to the worker, the upload and
the events route. The route state becomes `(Database, EventTiming,
Announcer)`. `Library::announcer()` returns it, and its `send(Notice)` is
public, so a test can send notices directly.

The route handler `open` subscribes before it answers 101, and moves the
receiver into the socket's task through `on_upgrade`. Subscribing inside
the task would leave a gap: the client sees the 101, opens, and loads the
list, while a change committed before the task first runs goes to no
receiver. That load can read the state from before the change, so the page
would show it until the Asset next changed.

The channel holds 256 notices for each receiver. A receiver that falls
further behind gets `RecvError::Lagged`, and its socket closes with 1011.
Lag is measured at the server: it is how far the socket's task is behind
the broadcast, not how much the client has read. A client that reads
nothing makes the task's sends wait, and decision 5 bounds that wait.

Alternatives:

- PostgreSQL `LISTEN`/`NOTIFY`. It would let several processes share
  messages, but ADR-022 already allows one process per database. It needs
  a held connection, and a payload limit of 8,000 bytes that a long name
  could reach.
- One `mpsc` sender per socket in a shared registry. It gives the same
  result with more code: registration, removal and a fan-out loop.

### 2. Read, then send, under one lock

The `Announcer` sends through one method:

```rust
async fn announce(&self, database: &Database, goal: &str, asset: Uuid, log: &Log)
```

It takes a `tokio::sync::Mutex`, reads the Asset with
`database.asset(asset, goal)`, builds `{"type":"asset","asset":<entry>}`
with `assets::entry`, sends it, and releases the lock.

The lock makes the order of reads the order of sends. So when the upload's
read sees `pending` and the worker's later read sees `running`, the
sockets get `pending` before `running`. Without the lock, the upload's
older read could reach the socket last and show `Pending` for a goal that
is running. Any change made after a read is followed by its own announce,
whose read comes later, so the last message always shows the latest state.

When the read fails, `announce` logs
`the Asset message for asset <id> could not be built: <error>` and sends
`Notice::Lost`. When the Asset is missing, which cannot happen for an
original with a goal, it logs the same line and sends `Lost` too.

Alternatives:

- Build the message from what the caller holds. The worker holds the goal's
  state but not the name or whether a preview exists, so it would need a
  read anyway.
- Add a sequence number or `updated_at` to each message and let the page
  drop older ones. That adds a field to the contract, and the page would
  still need the server to send the latest state last.

### 3. Who announces, and when

- **Upload.** `assets::save` calls `announce` after `ingest` returns
  `Ingested::Created`, and before it wakes the worker. `save` runs in its
  own spawned task, so a client that goes away does not stop the message.
  `Found`, `Refused` and errors announce nothing (D4).
- **Worker.** The loop in `processing::start` calls `announce` after
  `claim_next` returns a goal, and again after every return from the
  goal's task, whatever state it returns. `carry_out` returns `Running`
  when it could not record a run or the final state, and a preview may
  already have committed in the run's transaction
  (`server/crates/core/src/operations.rs`). The message then shows that
  preview, with `processing` `running`, as PostgreSQL holds it. Only a goal
  task that ends without returning, because it panicked or shutdown
  aborted it, announces nothing more.
- **Start step.** `processing::recover` announces nothing (D5).

The worker awaits `announce`, so one read sits between two goals. The
upload awaits it too, so its 201 waits for one read.

### 4. One message type for a new Asset and a changed one

The socket sends `{"type":"asset","asset":{…}}` for both cases. The page
does the same thing with either: it replaces the card with that id, or
adds one at the end (D6). Two types would add a contract the page does not
need.

### 5. The socket loop sends notices

`watch` in `events.rs` gains one `select!` branch on the receiver:

- `Ok(Notice::Asset(text))`: first check the session with the existing
  `recheck`, held to the silence deadline. Close with 1008 when the session
  is gone, and with 1011 when PostgreSQL cannot be read, as the heartbeat
  does. Then send the text message, held to the same deadline. A send that
  fails or times out ends the connection, as for the heartbeat.
- `Ok(Notice::Lost)` or `Err(Lagged(_))`: close with `close_code::ERROR`
  (1011) through the existing `close`.
- `Err(Closed)`: the `Library` is gone, so the router is gone; end the
  loop.

The session check before each message keeps library data behind a live
session, as asset-library's "All library data requires an administrator
session" requires. A new upload's name and id are data the revoked session
never saw, so the 30-second recheck alone is not enough.

`close` holds the close frame's send to `CLOSING_GRACE`, and drops the
connection when the send does not finish in time. Today that send has no
limit, so a client that reads nothing would keep the task waiting.

### 6. The web passes messages and openings to the Library

- `watchSession(onSignedOut, feed)` takes a second argument with two
  callbacks: `opened()`, called from the socket's `onopen`, and
  `message(data)`, called from `onmessage` after `hush()`.
- `Access` makes one feed for each signed-in username, with
  `createLibraryFeed()` in a new `web/src/libraryFeed.ts`: a small
  publisher that the Library can subscribe to and unsubscribe from. It
  passes the feed to `watchSession` and to `SignedIn`, which passes it to
  `Library` only. `AssetPage` gets nothing (D8).
- The feed lives as long as the socket's effect, which is keyed on the
  username. A second sign-in for the same username can mount a new
  signed-in view, with a new `key`, while the socket stays open. That new
  view gets the same feed, so its Library subscribes to the socket that is
  open. A feed made per view would leave the new Library on a feed that no
  socket feeds.
- `Library` subscribes in an effect:
  - On `opened`, it clears the kept messages and loads the list again, by
    raising `generation`. The existing effect aborts any pending load, so
    that load gives way. The kept messages are cleared because the new
    list is read after the socket opened, so it is at least as new as any
    of them.
  - On `message`, it parses the JSON, checks `type === "asset"`, and checks
    `asset` with the existing `toEntry`. A message that fails any check is
    ignored. While the list is loading, the entry is kept in a ref, in
    arrival order. While the list is loaded, the entry is applied at once.
    While the list has failed, the entry is dropped.
  - When a list load lands, the Library applies the kept entries in order,
    then clears them.
  - Applying an entry replaces the item with the same id in place, or
    appends it. The list sorts by ingest time, the transaction's `now()`,
    while messages arrive in commit order. So two uploads that run at the
    same time can appear in one order from messages and in the other after
    the next load. The plan keeps that: the next load shows the list's
    order (D6). The card's key is already `id` plus `imageUrl`, so a new
    preview gives a new card, as it does after a list load today.
- The reload after a saved upload stays as it is. With the messages it is
  no longer needed, but removing it would change `image-upload`
  requirements this story does not need to touch.

### 7. Tokens

The change adds no semantic or component token. The Library's cards and
state words keep the styles they have.

## Risks / Trade-offs

- [Each Asset message costs every open socket one session read.] → A
  single administrator has few tabs open, and each read is one indexed
  lookup. The read keeps a revoked session from receiving library data.
- [Each change costs one PostgreSQL read, and the worker and the upload
  wait for it under one lock.] → One read is small next to an Operator's
  run. The lock is held only for the read and the send, which does not
  block: `broadcast::send` never waits for a receiver.
- [A burst of more than 256 changes closes the sockets whose tasks fell
  behind, and so does a client that reads too slowly, because its task's
  sends wait.] → The page reconnects and reloads the list within about 5
  seconds, so it shows the right state. A single administrator's uploads go
  one at a time, so a burst that size is unlikely. A client that reads
  nothing is dropped at the silence deadline, and its close frame's send
  is held to `CLOSING_GRACE`.
- [A failed read closes every socket, and the page reloads the list while
  PostgreSQL may still be down.] → The page's existing reconnect asks
  `GET /api/session` every 5 seconds until it answers 200, and the list
  shows its error and Retry control if it cannot load.
- [A message kept during a load could show an older state over a newer
  list.] → A newer state was made by a change whose message comes after
  the kept one, on the same socket, so the Library applies it last. When
  the socket closed in between, the opening clears the kept messages
  before the new list loads.

## Migration & Rollback

N/A. No data changes shape. The web shell and the server ship together. A
page from before this change reads no message content, so it is not
affected by the new message. Rolling back is reverting the change.

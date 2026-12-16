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
- No upload answer and no worker step waits for a message to be read or
  sent.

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
- **New seam: the socket task gate.** `Tuning` gains `socket_gate`, an
  optional `Arc<tokio::sync::Semaphore>` that is `None` by default. When a
  test sets it, taking one permit is the first thing each socket's upgrade
  task does, so the test decides when each socket's task starts (decisions
  1 and 5).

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
Announcer, Option<Arc<Semaphore>>)`. `Library::announcer()` returns it, and its `send(Notice)` is
public, so a test can send notices directly.

The route handler `open` subscribes before it answers 101, and moves the
receiver into the socket's task through `on_upgrade`. Subscribing inside
the task would leave a gap: the client sees the 101, opens, and loads the
list, while a change committed before the task first runs goes to no
receiver. That load can read the state from before the change, so the page
would show it until the Asset next changed.

The route state also holds the socket task gate from `Tuning`, as it holds
`EventTiming` today. Production builds the route with no gate. When a test
sets one, taking a permit from it is the first thing the upgrade task does,
before anything else, a subscription included. The 101 test uses it to
hold the task back: it receives the 101, sends a notice with `send`, and
only then adds a permit. A subscription anywhere in the task, even at its
start, comes after the permit, so that notice would reach no receiver and
the test would fail. Without the gate the test could pass by chance,
because the server's upgrade task may run before the client sees the 101.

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

### 2. One reading task, fed by a queue that no caller waits on

Callers ask for a message with one method, which is not `async`:

```rust
fn request(&self, goal: &str, asset: Uuid)
```

`request` puts `(goal, asset, deadline)` on an unbounded
`tokio::sync::mpsc` queue and returns at once. `deadline` is the time of the
request plus the read limit. Because it is not `async`, no caller can wait on a
read: the upload's 201 and the worker's next claim never depend on
PostgreSQL answering the read for a message.

One reading task takes the requests in order. `Announcer::start(database,
log)` spawns it where the app is built, beside the worker's start. For each
request it reads the Asset with `database.asset(asset, goal)`, held to the
request's deadline, builds `{"type":"asset","asset":<entry>}` with `assets::entry`,
and sends it before it takes the next request. The read limit is 5 seconds.
`Tuning` gains `announce_read`, 5 seconds by default, so a test can make it
short.

One task makes the order of reads the order of sends. So when the upload's
read sees `pending` and the worker's later read sees `running`, the sockets
get `pending` before `running`. Each change asks for its message after its
commit, so that message's read comes after the change. So the last message
for an Asset shows its latest state.

When the read fails, or has not finished by the request's deadline, the
task logs `the Asset message for asset <id> could not be built: <error>`
and sends `Notice::Lost`. When the Asset is missing, which cannot happen for
an original with a goal, it logs the same line and sends `Lost` too. A
request whose deadline has passed before its read starts counts as a read
that did not finish.

Before it sends `Lost`, the task takes every request then in the queue and
discards it, with no read and no log line. Only then does it send `Lost`.
Each socket that gets the `Lost` closes, and the page loads the list again
after it reconnects. That load reads after every discarded request's
change, so the discarded messages are not needed. The order matters. A
socket that subscribes after the `Lost` gets no `Lost`, and its list read
can come before a change whose request is queued after that `Lost`. If the
task discarded after it sent, it could discard that request too, and the
socket would never learn of the change. Discarding first means that every
request queued after the `Lost` is read and sent.
So the 5-second clock starts at the request, not at its read: no request
waits on a stalled read before it, and `Lost` goes out within 5 seconds of
the oldest request that cannot be read. Each `Lost` empties the queue, so
the queue holds no more than 5 seconds of requests, and each request is a
goal name, an id and a time. Each socket closes as soon as its task takes
the `Lost`, unless the task is inside a send, which decision 5 holds to the
next check.

The failed read is tested in two parts, because a served app cannot make
one Asset read fail while goal writes and session checks still work. Unit
tests in `announce.rs` run the reading task:

- over a `Database` whose pool is closed: it sends `Notice::Lost` and logs
  exactly one line that names the Asset's id;
- with a read limit of 1 second, while another transaction holds
  `LOCK TABLE public.assets IN ACCESS EXCLUSIVE MODE`: two `request` calls
  for two Assets return at once, and within 2 seconds of the first the task
  sends exactly one `Notice::Lost` and logs exactly one line, which names
  the first Asset's id. A task that read the second request after the
  first timed out would send its `Lost` after 2 seconds, or log a second
  line, and fail.
- that a request made while `Lost` is sent survives. A test that waits to
  receive `Lost` cannot catch the wrong order: the task can send and then
  discard in one turn, before the test runs. So the step that discards
  the queue and sends `Lost` is one function, which takes the send as a
  closure. The test's closure puts a new request on the queue and then
  sends, so it stands for a page that subscribes and asks at that moment.
  After the step returns, that request is still in the queue. A step that
  sent before it discarded would discard it, and the test fails every
  time.

An integration test in `events.rs` sends `Notice::Lost` with `send` while
two sockets are open, and checks that both close with 1011. A second
integration test, with `announce_read` at 1 second, opens two sockets that
read, locks `public.assets` as above, and calls `request` through
`Library::announcer()`. Both clients receive a 1011 close within 2 seconds
of the request (instance-access "A read that does not finish").

The time to that close has two parts: the read limit, by which `Lost` goes
out, and the close that follows, which `close` holds to `CLOSING_GRACE`,
5 seconds. So the scenario allows 10 seconds with the default 5-second read
limit. A third part comes first when a socket's task still has earlier
Asset messages to send: the broadcast keeps order, so the task takes the
`Lost` only after it has sent them, each after its session check. That
keeps every earlier message, which the page can still use, and the close
follows them. The scenario names sockets with no earlier message to send,
so this part is zero there; the requirement says that the close follows
the earlier messages. The test's clients read, so they receive the close as soon as the
socket sends it; the test allows the 1-second read limit plus 1 second.

Alternatives:

- Await the read in the caller under a shared lock, as round 5 of the plan
  review found: a read stuck on a lock then holds back the 201 and the
  worker with no limit.
- Build the message from what the caller holds. The worker holds the goal's
  state but not the name or whether a preview exists, so it would need a
  read anyway.
- Add a sequence number or `updated_at` to each message and let the page
  drop older ones. That adds a field to the contract, and the page would
  still need the server to send the latest state last.

### 3. Who announces, and when

- **Upload.** `assets::save` calls `request` after `ingest` returns
  `Ingested::Created`, and before it wakes the worker. `save` runs in its
  own spawned task, so a client that goes away does not stop the message.
  `Found`, `Refused` and errors announce nothing (D4).
  `ingest` can return an error after its commit landed, when the commit's
  acknowledgement is lost (`tx.commit()` in
  `server/crates/core/src/assets.rs`). The upload then sends no message,
  because it does not know the Asset's id. `save` already wakes the worker
  after any end of the transaction. When the worker claims the goal, its
  `running` message announces the Asset. When the claim's own
  acknowledgement is lost too, `claim_next` returns an error, the goal
  stays `running` until the next start (ADR-022), and no message comes. The
  next list load shows the Asset in either case. The asset-library delta
  promises no more than that.
- **Worker.** The loop in `processing::start` calls `request` after
  `claim_next` returns a goal, and again after every return from the
  goal's task, whatever state it returns. `carry_out` returns `Running`
  when it could not record a run or the final state, and a preview may
  already have committed in the run's transaction
  (`server/crates/core/src/operations.rs`). The message then shows that
  preview, with `processing` `running`, as PostgreSQL holds it. Only a goal
  task that ends without returning, because it panicked or shutdown
  aborted it, announces nothing more.
- **Start step.** `processing::recover` announces nothing (D5).

Neither the worker nor the upload waits for the read (decision 2).

A message reports the Asset's state when its request is read, not the
change that asked for it. A goal that finishes before the reading task
takes the claim's request gives a `satisfied` message where `running` was
asked for. D9 says which changes ask for a message, and that holds; it
does not promise that the page sees every state. The tests that need a
`running` message hold the goal's Operator until they have seen it.

A worker already inside `claim_next` can claim a new goal before `save`
asks for the upload's message. The upload's read then comes later and can
see any later state, `satisfied` included. So a socket can get two
`satisfied` messages for one Asset, both true. The processing-goals
scenario "Running, then done" asserts that every message after the first
`satisfied` one is `satisfied` too, not that no message follows it.

### 4. One message type for a new Asset and a changed one

The socket sends `{"type":"asset","asset":{…}}` for both cases. The page
does the same thing with either: it replaces the card with that id, or
adds one at the end (D6). Two types would add a contract the page does not
need.

### 5. The socket loop sends notices

`watch` in `events.rs` gains one `select!` branch on the receiver:

- `Ok(Notice::Asset(text))`: first check the session with the existing
  `recheck`, held to the check limit below. Close with 1008 when the session
  is gone, and with 1011 when PostgreSQL cannot be read, as the heartbeat
  does. Then send the text message, held to the connection deadline below. A
  send that fails or times out ends the connection with no close frame.
  The instance-access requirement "A send the client cannot take ends the
  connection" states this.
  A check that finds the session live allows the one frame after it, as
  the upgrade allows the socket. A sign-out can commit between the check
  and the send, so the frame after that check still goes out. No lock
  joins the two: the frame holds an entry the session could read when the
  check ran, and the next message's check, or the 30-second recheck,
  closes the socket.
- `Ok(Notice::Lost)` or `Err(Lagged(_))`: close with `close_code::ERROR`
  (1011) through the existing `close`.
- `Err(Closed)`: the `Library` is gone, so the router is gone; end the
  loop.

**The wait limits.** The loop runs one wait at a time: a session check or
a send. While it waits, it runs no other session check. So without a limit,
a client that reads slowly, or a session lookup stuck on a lock, could hold
off the 30-second check for up to the silence window, 60 seconds, and a
revoked session would keep its socket that long. Two limits stop that:

- **A send** is held to the connection deadline: the earlier of the
  silence deadline and the time of the next heartbeat check. The loop keeps
  that time in a variable, `next_check`, and moves it one heartbeat
  interval on at each tick. A send still waiting at the deadline ends the
  connection with no close frame. This covers the Asset message's send and
  the heartbeat's text and ping.
- **A session check** is held to the earlier of the silence deadline and
  5 seconds after the check starts; the heartbeat's own check, to 5 seconds
  after its tick was due. `EventTiming` gains `check`, 5 seconds
  by default, so a test can make it short. A check still waiting then
  counts as PostgreSQL that cannot be read, as `recheck` already treats a
  check still waiting at its deadline, so the socket closes with 1011. This
  covers the check before an Asset message, the heartbeat's check, and the
  check after a client message. A limit that ran to the next heartbeat
  check, as round 6 planned, would let the heartbeat's own check, which
  starts on the tick, wait a whole interval more.

So the close of a revoked session's socket starts within 35 seconds of the
deletion. The first check that starts after the deletion starts by the next
heartbeat tick, at most 30 seconds later: a send in progress ends by that
tick. A check in progress at the tick, such as one before an Asset message,
can run past it, so the heartbeat's check is held to 5 seconds after its
tick was due, not after it starts. That check then ends within 5 seconds of
the tick. When PostgreSQL answers it, the
server closes with 1008, within 35 seconds of the deletion: 30 seconds to
the check's start, plus the time the lookup takes. When PostgreSQL does not
answer it within 5 seconds, the server cannot tell that the session is
gone, and closes with 1011, also within 35 seconds of the deletion. So the
spec promises that the check starts within 30 seconds and the close within
35, as the heartbeat's own scenario already allows 35 seconds for a
30-second interval. The 30 seconds that instance-access promised before
this change could not hold for a lookup that takes any time. On 1008 the
page signs out at once. On 1011 it asks `GET /api/session`, signs out when
that answers 401, and reconnects only when it answers 200.

`close` holds the close frame's send to `CLOSING_GRACE`, 5 seconds, so the
connection ends at most 5 seconds after the close starts. A client that
reads receives the close frame at once. A half-sent frame cannot be
followed by a close frame, so ending the connection is the only way out of
a send that has not finished. The instance-access requirements "The open
socket closes when its session is gone" and "A wait the client or database
cannot finish ends the socket" say this.

These limits also cover the heartbeat's check and send, which today wait
up to the silence deadline. The change touches them because the 30-second
promise is restated in this change's instance-access delta. The existing
test `recheck_that_stalls_past_the_silence_window_closes_with_1011` still
holds: its socket closes with 1011, only sooner.

Two tests stall a check. Both use an `EventTiming` with a heartbeat of 10
seconds, a silence window of 60 seconds and a `check` of 1 second, and hold
`LOCK TABLE public.sessions IN ACCESS EXCLUSIVE MODE` in another
transaction, as the existing test does.

- **Before an Asset message.** The test opens a socket, takes the lock and
  sends one `Notice::Asset` with `send`. The client receives a 1011 close
  within 3 seconds. A check held to the silence deadline would close it
  after 60 seconds, and the test would fail.
- **On the heartbeat tick after a deletion.** The test opens a socket,
  deletes the session row, then takes the lock before the first heartbeat
  tick. The heartbeat's check starts on the tick and stalls. The client
  receives a 1011 close within 2 seconds of the tick: 12 seconds after the
  socket opened. A check held to the next heartbeat check would close it
  10 seconds later, and the test would fail.

The session check before each message keeps library data behind a live
session, as asset-library's "All library data requires an administrator
session" requires. A new upload's name and id are data the revoked session
never saw, so the 30-second recheck alone is not enough.

The revocation test runs with no gate, and with an `EventTiming` whose
heartbeat interval is longer than the test's 10-second deadline, so no
heartbeat check can be what closes the socket. It deletes the session row
before the upload, so the check before the message finds the session gone.
It reads every frame up to the 1008 close with a helper that keeps them,
because the existing `close_code` helper skips text frames, and asserts
that none of them is an Asset message.

`close` holds the close frame's send to `CLOSING_GRACE`, and drops the
connection when the send does not finish in time. Today that send has no
limit, so a client that reads nothing would keep the task waiting. So a
socket that falls behind closes with 1011 when its close frame goes out
within `CLOSING_GRACE`, 5 seconds, and otherwise its connection ends with
no close frame. The page reconnects either way.

The lag test uses the socket task gate to make one socket fall behind and
keep another up to date:

1. It opens socket B and adds one permit, so B's task runs.
2. It sends a probe notice with `send` and reads it on B, so B's task is
   past the gate and sending.
3. It opens socket A. A's receiver is subscribed, and A's task waits at
   the gate.
4. It sends 300 numbered notices with `send`, and reads each one on B
   before it sends the next, so B never falls behind.
5. It adds a permit for A, whose receiver is now more than 256 notices
   behind, and checks that A closes with 1011, and that B stays open and
   receives the next notice.

A server that closed every socket on one receiver's lag would fail this
test.

The tests for a client that reads nothing use an `EventTiming` with a short
heartbeat, such as 3 seconds, and a silence window of 60 seconds, so the
silence branch cannot be what ends the connection within the test. The
client sends nothing and reads nothing. The test sends 64 notices with
`send`, each of 1 MiB, so the 64 MiB cannot all fit in the operating
system's socket buffers, a send blocks, and the channel does not lag. One
second after the first heartbeat check is due, it reads again, and checks that it receives Asset messages and
then the end of the connection, with no close frame.

- In the first test the session stays live. Without the send deadline, the
  send finishes once the client reads, the loop goes on, and the
  connection stays open, so the test fails.
- In the second test the session row is deleted 1 second after the
  notices are sent, while a send waits. (Deleted before them, the check
  before the first message would close the socket with 1008 at once.)
  Without the send deadline, the send finishes once the client reads, and
  the check before the next message sends a 1008 close frame, so the test
  sees a close frame and fails.

A server that tried to send a 1011 close frame after the send timed out
would get it through once the client reads again, so these tests would see
it and fail too. A client cannot see the end of the connection without
reading what is before it, and reading lets a blocked send go on. So these
tests can tell a server that ends the connection within 1 second after the
check from one that keeps it open, but not the exact moment. The 1-second
margin is the tests' tolerance, as other timing tests in `events.rs` have
one.

### 6. The web passes messages and openings to the Library

- `watchSession(onSignedOut, feed)` takes a second argument with two
  callbacks: `opened()`, called from the socket's `onopen`, and
  `message(data)`, called from `onmessage` after `hush()`.
- `Access` makes one feed for each signed-in view, with
  `createLibraryFeed()` in a new `web/src/libraryFeed.ts`: a small
  publisher that the Library can subscribe to and unsubscribe from. It
  passes the feed to `watchSession` and to `SignedIn`, which passes it to
  `Library` only. `AssetPage` gets nothing (D8).
- The socket's effect and the feed are keyed on the signed-in view's key,
  the number of its session controller, not on the username. Today the
  socket's effect is keyed on the username (`web/src/Access.tsx`). But a
  sign-out and a second sign-in for the same username can both land before
  React re-renders, so the new view would keep the old session's socket.
  That socket's token no longer names a session, so its next check closes
  it with 1008, and `sessionLost` would then sign out the new session.
  Keyed on the view's key:
  - a second sign-in that keeps the controller, as after a double submit,
    keeps the view, its socket and its feed;
  - a new session gets a new controller and key, so a new socket and a new
    feed, and the old socket's effect is cleaned up. A late 1008 from the
    old socket then reaches a `watchSession` that has stopped, so it does
    not sign out the new view.
- The key alone leaves one gap. A sign-in replaces `sessionRef.current`
  when it builds the new view, before React cleans up the old socket's
  effect. A 1008 from the old socket in that gap would reach
  `sessionLost`, which aborts whatever controller `sessionRef` holds, and
  so sign out the new session. So the effect binds the socket's sign-out
  to its own view: it passes `watchSession` a callback that captures the
  view's `session` controller, and calls `sessionLost` only when
  `sessionRef.current` is still that controller. A 1008 from an old socket
  then does nothing, before its cleanup or after it.
- The old view's Library has the same gap. Its list load, which this change
  starts again each time the socket opens, can answer 401 in that window,
  and `Library` calls its `onSessionLost`. So `Access` makes the bound
  callback once for each view, keyed on the view's key, and passes the same
  callback to `watchSession` and to `SignedIn` as `onSessionLost`. A 401
  from the old view's load then does nothing either.
- A double submit whose second answer keeps the controller also keeps the
  socket, which holds the first answer's token until it reopens. That is
  how the socket works today (`web/src/eventsSocket.ts`), any reconnect
  picks up the current cookie, and that session lasts 30 days
  (`server/crates/core/src/access/session.rs`). This change leaves it as
  it is.
- `Library` subscribes in an effect:
  - The load effect keeps its `AbortController` in a ref, `loadRef`, as
    well as aborting it in its cleanup.
  - On `opened`, it first aborts the controller in `loadRef`, then keeps
    `pendingRef` set, clears the kept messages and raises `generation`.
    The abort comes before React cleans up the effect, after the next
    render, so an answer that lands in that gap, such as a late 503, finds
    its signal aborted and changes nothing: not the list, not `pendingRef`.
    Messages from then on wait for the new list. The kept messages are
    cleared because the new list is read after the socket opened, so it is
    at least as new as any of them.
  - A ref, `pendingRef`, says whether a list request is pending. It starts
    `true`, because the Library loads the list on mount. The load effect
    sets it when it starts a request and clears it when that request
    lands, unless its signal was aborted. It does not depend on what the Library shows: the
    reload after a saved upload (`saved`) keeps the loaded list on screen
    while its request is pending.
  - When a list load lands, the Library calls `setList(result)`, then, in
    the same callback, applies the kept entries in order over it with one
    functional update, `setList((list) => …)`, clears them and clears
    `pendingRef`. So a reload whose answer is older than a message, such
    as `running` after a `satisfied` message, does not overwrite that
    message.
  - On `message`, it parses the JSON, checks `type === "asset"`, and checks
    `asset` with the existing `toEntry`. A message that fails any check is
    ignored. While `pendingRef` is set, the entry is kept in a ref, in
    arrival order, whatever the Library shows. Otherwise it is applied with
    a functional update, `setList((list) => …)`, which applies the entry
    when `list` is a loaded list and returns `list` unchanged when it is
    the error. React runs functional updates in the order they were
    queued, so this one sees the list result queued before it, even when
    React has not yet rendered that result. The Library never decides from
    the `list` it last rendered.
  - Applying an entry replaces the item with the same id in place, or
    appends it. The list sorts by ingest time, the transaction's `now()`,
    while messages arrive in the order the server reads their entries
    (decision 2). So two uploads that run at the same time can appear in
    one order from messages and in the other after the next load. The plan
    keeps that: the next load shows the list's order (D6). The card's key
    is already `id` plus `imageUrl`, so a new preview gives a new card, as
    it does after a list load today.
  - `toEntry` keeps two more fields, so the rule below can be applied:
    `currentVersionId`, from `current_version_id`, and `processing`, the
    state as the server sends it. `Entry` gains both.
  - An entry whose `current_version_id` differs from the item's replaces
    it as a whole, preview included: a preview belongs to one version.
  - Applying an entry never takes an image backwards. When the item with
    the same id has the same `current_version_id`:
    - an entry whose `processing` state comes earlier than the item's, in
      the order `pending`, `running`, then any of `satisfied`,
      `needs_attention` and `blocked`, is ignored as a whole;
    - otherwise, when the item has a `preview_url` and the entry's is
      `null`, the Library keeps the item's preview and takes the rest from
      the entry.
    The rule rests on how a version changes while one server process runs.
    Its goal only moves forward: `claim_next` sets `pending` to `running`,
    and `carry_out` sets `running` to a final state
    (`server/crates/core/src/goals.rs`). Only the start step,
    `goals::recover`, moves a goal back, and it runs before any socket
    opens (D5). A version's preview, once committed, stays: core offers no
    way to change or delete a version (`server/crates/core/src/assets.rs`,
    module comment). So an earlier state, or a `null` beside a known
    preview, of the same version is always the older read. A restart closes
    the socket, and the page loads the list again when the new one opens;
    a list load always replaces what the Library shows, so a state that
    went back at the start shows.
    This closes a gap in the kept messages. A message read before the
    list's read can reach the page after `opened`, while the list request
    is pending: for example a `pending` message from the upload, read
    before the worker's claim. When the claim's acknowledgement is lost,
    the worker asks for no `running` message (decision 3), so nothing
    would correct the kept `pending` until the next start. Or a `running`
    message read at the claim, before the run's transaction committed the
    preview (`server/crates/core/src/operations.rs`), would hide the
    preview until the goal's final message.
    The rule bets that no goal moves back while the server runs. A later
    story that adds a way to run a goal again, such as a retry for
    `needs_attention`, must revisit it, for example by adding the goal's
    `updated_at` to the entry.
- The race tests must reach the window they test. The sign-in and the
  list answer reach `signedInView` and `setList` only after
  `await response.json()`, so a socket event delivered in the same `act`
  could come first. Each race test therefore, inside one async `act`,
  answers the request, flushes its promise continuations, and only then
  delivers the socket event, before React renders. Each such test is
  confirmed to fail without its guard: the bound sign-out callback, the
  functional `setList` update, or the abort in `opened`.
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
- [A sign-out that commits between a message's session check and its send
  lets that one frame out.] → The check is the point of authorization, as
  the upgrade is for the socket. The frame holds an entry the session could
  read when the check ran, and the next check closes the socket with 1008.
  Closing the gap would need a lock shared with sign-out, for one frame.
- [The socket task gate is test code in the production route state.] → It
  is `None` unless a test sets it, as `EventTiming` is a test's to change,
  and with `None` the task starts at once, as it does today.
- [Each change costs one PostgreSQL read.] → One read is small next to an
  Operator's run, and neither the worker nor the upload waits for it
  (decision 2). `broadcast::send` never waits for a receiver.
- [A stuck read delays every message behind it in the reading task's
  queue.] → The read limit, 5 seconds, ends it. The task then sends
  `Notice::Lost`, every socket closes, and the page reloads the list.
- [A burst of more than 256 changes closes the sockets whose tasks fell
  behind, and so does a client that reads too slowly, because its task's
  sends wait.] → The page reconnects and reloads the list within about 5
  seconds, so it shows the right state. A single administrator's uploads go
  one at a time, so a burst that size is unlikely. A client that reads
  nothing is dropped by its next heartbeat check at the latest (decision
  5), and a close frame's send is held to `CLOSING_GRACE`.
- [A send that is cut off at the next check ends a slow but live client's
  connection.] → The page reconnects and reloads the list. A client that
  cannot take a message in a whole heartbeat interval, 30 seconds, is
  rare, and the revocation promise, a check within 30 seconds, needs the bound.
- [A failed read closes every socket, and the page reloads the list while
  PostgreSQL may still be down.] → The page's existing reconnect asks
  `GET /api/session` every 5 seconds until it answers 200, and the list
  shows its error and Retry control if it cannot load.
- [A message kept during a load could show an older state over a newer
  list.] → A newer state was made by a change that asks for its message
  right after its commit, so that message comes after the kept one, on the
  same socket, and the Library applies it last. And a kept message never
  takes an image backwards (decision 6), even when no later message comes. When the socket closed in
  between, the opening clears the kept messages before the new list loads.
- [Two `satisfied` messages can reach a socket for one Asset, when a
  worker claims the goal before the upload asks for its message.] → Both
  show the Asset's latest state, so the Library applies the same entry
  twice, with no visible change. The tests do not assert that only one comes (decision 3).

## Migration & Rollback

N/A. No data changes shape. The web shell and the server ship together. A
page from before this change reads no message content, so it is not
affected by the new message. Rolling back is reverting the change.

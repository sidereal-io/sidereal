## Context

- `server/crates/server/src/assets.rs` runs the upload's Operators inline.
  `save()` ingests the file, then calls `run_operator` for each id in
  `Library.upload_operators` (file size, header, preview), in order, inside a
  spawned task. The 201 waits for all three. The preview run first takes the
  one preview slot through `WorkerRunner::admit` (`preview.rs`).
- `run_operator` (`server/crates/core/src/operations.rs`) records one
  `operation_runs` row as `running`, then `succeeded` or `failed`. A row
  whose outcome update fails stays `running` forever. The row has no goal,
  and `actor_user_id` is `NOT NULL`.
- `find_or_create_asset` (`server/crates/core/src/assets.rs`) commits the
  Asset and its version in one transaction. `AssetRecord` feeds the list,
  the read and both upload answers through `entry()`.
- `main.rs` initializes PostgreSQL, pairs storage, starts the session sweep,
  then binds. Nothing runs at start for Assets.
- Core is domain-agnostic: it may hold goals, queues and reconciliation, but
  not which image Operators make up a goal (AGENTS.md, ADR-002, ADR-006).
  `plugin-abi` is public API; this change leaves it alone.
- The web validates every entry strictly (`web/src/entry.ts`,
  `AssetPage.tsx`'s `assetOf`): an unexpected field value makes the whole
  answer invalid.
- `DESIGN.md` says the filename is a Library image's only label, and the
  asset page column holds the name and the facts. Status colors appear only
  in badges, and the Library has none.

## Goals / Non-Goals

**Goals:**

- One generic goal mechanism in core: record, claim, carry out, recover.
- The server names the `processed` goal's Operators, as it names the upload
  Operators today.
- Every run and goal outcome survives a stop at any point.
- No message that reaches the API holds a path or a driver error.

**Non-Goals:**

- More than one worker, or a memory budget (#591).
- Goals declared by packs through `plugin-abi`, policies or selectors.
- Reusing a run across two versions that share a hash (see Decision 5).
- Live updates of the Library or the asset page (#530).
- More than one server process per database.

## Test Seams

- **Primary test seam:** the server's integration suite,
  `server/crates/server/tests/assets.rs`, with its harness that builds the
  app over a real PostgreSQL and storage. It gains two helpers: `settle()`,
  which waits, with a time limit, until no goal is `pending` and the worker
  holds no goal, so a goal left `running` after an unrecorded run does not
  hang it; and `restart()`, which runs the start recovery over the same
  database and storage and builds a new app, as a new process would.
- **Process seam:** `server/crates/server/tests/journey.rs` starts the real
  binary. One journey stops the process while a goal is unfinished and
  starts it again, which proves that `main.rs` itself runs the recovery.
- **Existing seams reused:** core's operation tests
  (`server/crates/core/src/operations/fixture.rs`) for recovery and reuse
  rules below the server; `web/src/Library.test.tsx` and
  `web/src/AssetPage.test.tsx` for the screens; `web/e2e/upload.spec.ts`
  for the end-to-end upload, which now reloads the Library until the image
  shows `Done`.

## Scrutiny Tier & Blast Radius

- **Tier:** high
- **Blast radius:** a migration on `operation_runs` and a new table; core's
  ingest and run paths; the server's upload, list and read routes and its
  start sequence; the API shape the web reads; two web screens and
  `DESIGN.md`. A fault here can leave images unprocessed or make the list
  answer 503.

## Decisions

### 1. Goals are rows in `processing_goals`, and runs link to them

Migration `7_processing_goals.sql` adds:

- `processing_goals (id UUID PK, asset_version_id UUID NOT NULL REFERENCES
  asset_versions, goal TEXT NOT NULL, state TEXT NOT NULL CHECK (state IN
  ('pending','running','blocked','satisfied','needs_attention')),
  actor_user_id BIGINT NULL REFERENCES users, messages TEXT[] NOT NULL
  DEFAULT '{}', queued_at TIMESTAMPTZ NOT NULL, updated_at TIMESTAMPTZ NOT
  NULL, UNIQUE (asset_version_id, goal))`, with a check that `messages` is
  empty unless the state is `needs_attention`, and an index on
  `(state, queued_at)` for the claim.
- `operation_runs.goal_id UUID NULL REFERENCES processing_goals`, null for
  runs recorded before goals existed.
- `operation_runs.actor_user_id` drops `NOT NULL`: a run for a backfilled
  goal has no user.
- an index on `operation_runs (asset_version_id, operator_id,
  operator_version) WHERE status = 'succeeded'`, so the reuse lookup of
  Decision 5 stays an index probe when the first start backfills every
  older image.

The messages live on the goal, not only on the runs, so reading an Asset
needs no query over run history. `schema/catalog.sql` and a new
`schema/7.json` follow the migration.

*Alternatives:* derive state and messages from `operation_runs` alone. That
cannot express `pending` or `blocked`, which have no run. A goal column on
`asset_versions` would not allow a second goal later.

### 2. Core holds a domain-agnostic goal module; the server holds the plan

A new `server/crates/core/src/goals.rs` exposes:

- `GoalPlan { name: String, operators: Vec<String> }`, built by the server.
- recording a goal in the Asset's transaction: `find_or_create_asset` gains
  the goal name and actor, and inserts the `pending` row only on the create
  path. The found path changes nothing (D9).
- `claim_next(database, goal)`: `UPDATE processing_goals SET state =
  'running' WHERE id = (SELECT id … WHERE state = 'pending' ORDER BY
  queued_at, id FOR UPDATE SKIP LOCKED LIMIT 1) RETURNING …`. The claim
  commits at once; no transaction stays open during a run.
- `carry_out(…, goal, plan)`: runs each Operator of the plan in order
  (Decision 5 for reuse), passes the goal's id and actor into
  `RunRequest`, then finishes the goal (Decision 6).
- `recover(database, has_storage, plan)`: the start step of Decision 4.

The server replaces `Library.upload_operators` with a `GoalPlan` named
`processed` holding `FILE_SIZE`, `READ_HEADER` and `MAKE_PREVIEW`. The test
hook `with_upload_operators` becomes `with_goal_operators`.

*Alternative:* packs declare the goals their Operators provide, as ADR-006
foresees. That changes `plugin-abi`, the public contract, before policies
exist to use it. The plan moves to packs when policies arrive.

### 3. One worker task per server, woken by the upload

The server starts one tokio task after start recovery. A server with no
managed storage starts none: its goals are `blocked`. It loops: claim the
next `pending` goal, carry it out, repeat; when none is left, wait on a
`tokio::sync::Notify`. The upload signals it once the Asset's transaction
has ended, whether or not the commit reported success, from the spawned
task that a client going away does not stop. A spurious wake only finds no
goal; a commit that succeeded but reported an error still wakes the worker.
A failed
claim (PostgreSQL unavailable) waits 5 seconds before the next try. Each
goal is carried out in its own spawned task, so a panic outside an Operator
leaves the goal `running` and the loop alive; the server logs it.

The upload no longer takes the preview slot through `admit`. One worker
means at most one preview run at a time; `WorkerRunner` keeps its own slot
and deadline unchanged. `Admission` and `admit` go once nothing calls them.

The 201 body is built from the record ingest returns, whose goal is
`pending`, so the answer does not race the worker. The worker may take the
goal before that answer reaches the client; the upload only promises not to
wait for a run.

*Alternatives:* a pool of workers (#591 adds it with a memory budget);
PostgreSQL `LISTEN/NOTIFY` for wake-up, which only matters with more than
one process; a periodic poll, which ADR-006 calls a sweep and D8 puts out of
scope.

### 4. Start recovery is one transaction before the server listens

`main.rs` calls `recover` after storage pairing and before binding. In one
transaction it:

1. records every `running` run `failed` with the reason `the server stopped
   before the run ended`;
2. inserts a `pending` goal, with no actor, for each version of an original
   (`assets.origin = 'source'`) that has none (D13);
3. with managed storage, sets every `running`, `blocked` and
   `needs_attention` goal to `pending` and clears its messages (D4); with
   none, sets every goal that is not `satisfied` to `blocked` and logs one
   line with the count (D14).

A failure stops the start, as a failed migration does: a server that cannot
write these rows cannot carry out goals either. The integration harness
calls the same function.

Step 1 is safe only with one server process per database, which is how
Compose runs Sidereal. A second process would see its peer's live runs
marked failed.

### 5. Reuse is keyed by version, Operator id and Operator version

Before each run, the worker looks for a `succeeded` run with the same
`asset_version_id`, `operator_id` and `operator_version`. If one exists, the
Operator does not run, and its values and preview stand. A version's bytes
never change, so its id fixes its hash: this is D5's key for every run a
goal makes.

A run over another version that shares the hash is not reused. Its facet
values and preview belong to that other version, and copying them would need
new provenance rules. Two originals share a hash only when they predate
repeat-upload detection.

### 6. A goal's final state follows a fixed order

After its last Operator, the worker sets the goal, with
`UPDATE … WHERE id = $1 AND state = 'running'`:

- `needs_attention`, with each failed run's reason in run order, when any
  run failed;
- else `blocked`, when an Operator was not registered
  (`OperationError::UnknownOperator`), logging
  `<operator id> is not registered; the goal of asset <id> is blocked`;
- else `satisfied`. `RunOutcome::NotAccepted` counts as done (D11).

An image failure wins over a server cause, because it stays after the
server is fixed; both re-run at the next start. When `run_operator` answers
`OperationError::Unrecorded`, the worker logs the existing
`run not recorded` line and still runs the plan's other Operators, as the
upload does today, so the log has one such line per run. After the last
Operator it sets no final state and leaves the goal `running` for the next
start, so a database fault does not spin.

### 7. Core records a fixed reason when it cannot open a stored object

`execute` in `operations.rs` records `the stored object could not be
opened`, and writes the `StorageError`, which names the path, to standard
error as `operator <id>: the stored object of version <id> could not be
opened: <error>`. Every other reason core or the image pack records is
already fixed text, apart from facet names, which are not paths.

### 8. The API carries the state as `processing`

`AssetRecord` gains `processing: GoalState` and, for a read,
`processing_messages: Vec<String>`. The asset queries take the goal name
and `LEFT JOIN` the current version's goal. A listed original with no goal
is a damaged database, so it answers 503, as a damaged facet does; ingest
and start recovery leave no such row. `entry()` adds `processing`; `read`
adds `processing_messages`.

### 9. The screens show the state as quiet text, with no new token

- `entry.ts`: `toEntry` maps `processing` to its word through a fixed table
  and refuses any other value. `Entry` gains `state`.
- Library: a second caption line, `library-state`, under the name:
  body-sm (`font-family-sans`, `font-size-12`, `line-height-18`,
  `font-weight-400`), `color-text-secondary`, `spacing-4` below the name.
- Asset page: a `Processing` line in the fact-line style, `spacing-12`
  under the facts, with its own hairline rules. When the state is
  `needs_attention`, each message follows as a body-sm line in
  `color-text-secondary`, `spacing-4` apart. While the image is expanded,
  it hides with the facts.
- `DESIGN.md`: the Library section says the name is followed by the state
  line; the asset page section adds the `Processing` line and its messages.
  No status color: `DESIGN.md` keeps status colors for badges, and the
  Showcase Library has none.

**Tokens added:** none. Every value above is an existing primitive or
semantic token.

## Risks / Trade-offs

- [Many server tests read facets or a preview straight after a 201] →
  `settle()` in the harness; the tasks update each test once, alongside the
  spec scenario it proves.
- [The first start after the upgrade runs every older image's goal, which
  can take hours of preview work on a large library] → one goal at a time,
  the same cost per image as an upload; the server answers requests
  meanwhile, and each image shows `Pending` until its turn.
- [A second server process over the same database would mark live runs
  failed] → Decision 4 states the one-process rule; Compose runs one.
- [A run whose outcome update fails stays `running` until the next start] →
  the goal stays `running` too, so the asset page shows `Running`; the next
  start records the run failed and runs the goal again.
- [Strict web validation turns one unexpected state into a list error] →
  the server writes only the five states, and the database checks them.
- [The Library does not refresh, so Nova sees `Pending` until a reload] →
  accepted by D7; #530 adds live updates.

## Migration & Rollback

- **Deploy:** migration 7 runs at start, then `recover` backfills goals and
  the worker starts on them. Nothing else is needed.
- **Rollback:** the previous build refuses a database that has migration 7
  (readiness reports a migration history mismatch), so a rollback means
  restoring the database backup taken before the upgrade. Stored objects
  need no change: previews made after the upgrade stay as unreferenced
  objects, as any failed publication leaves.

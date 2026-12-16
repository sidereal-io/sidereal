## Why

Today the upload runs the file-size, header and preview Operators before it
answers. A large TIFF holds the upload open, Nova cannot see whether
processing finished or failed, and a server that stops mid-run loses the
work. This story makes processing durable and visible, now that #526 has
added the slow preview run.

## What Changes

- The upload answers once the Asset, its version and its goal are
  committed, and does not wait for any run (D1). Its 201 body has
  `preview_url` `null` and `processing` `pending`, and reading the Asset
  before the worker has taken the goal has no facets yet.
- Each original's version gets one processing goal, `processed`, which
  covers the file-size, header and preview runs (D2). Its state is
  `pending`, `running`, `blocked`, `satisfied` or `needs_attention`, as
  `openspec/glossary.md` defines them (D12).
- Goals wait in a durable queue in PostgreSQL, with no external broker (D3).
  A worker in the server process carries each goal out apart from the
  upload, and may take it before the 201 reaches the client.
- At each start, the server runs again every goal that is not `satisfied`,
  including goals left `running` when it stopped and goals that need
  attention (D4). A run left `running` by a stopped server is recorded
  `failed`.
- A re-run reuses a run that already succeeded for the same version and the
  same Operator id and version, so it makes only what is missing (D5).
- A failed run sets the goal to `needs_attention` and keeps the run's
  message. The goal's other runs still run (D6). A goal the server cannot
  run, because it has no managed storage or an Operator is not registered,
  is `blocked` until a start where the cause is gone (D14). An Operator that
  does not accept the version does not stop the goal (D11).
- Originals uploaded before this change get a `pending` goal, so the next
  start gives them any file size, dimensions or preview they lack (D13).
  **BREAKING** for the image-upload spec: older images no longer stay
  without a preview.
- The list, the upload answers and the Asset read gain a `processing` field.
  The Asset read also gains the messages of a goal that needs attention.
- The Library shows each image's state word under its name. The asset page
  shows the state and, when the goal needs attention, each failed run's
  message (D10, D15). Neither screen updates by itself (D7).
- A repeat upload (409) runs nothing and changes no goal (D9).
- Out of scope: a memory-budget worker pool (#591), processing policies,
  selectors, a periodic sweep and a retry button (D8).

## Capabilities

### New Capabilities

- `processing-goals`: the processing goal of each original's version: how
  it is recorded, queued, carried out, reused, recovered at start, and
  which state and messages it ends in.

### Modified Capabilities

- `image-upload`: the upload answers before its runs; the runs happen
  through the goal; older images get their runs at the next start; the 409
  body and the Library show the processing state.
- `asset-library`: the list entry and the Asset read gain `processing`; the
  read gains the messages of a goal that needs attention.
- `asset-page`: the page shows the processing state and the failed runs'
  messages, which replaces "The asset page shows no processing failure".
- `asset-facets`: a run records the goal it served, and a run that Sidereal
  started for a goal no user asked for records no user.

## Impact

- **Database:** a new migration adds the goals table and links each
  operation run to its goal; `operation_runs.actor_user_id` becomes
  nullable. `server/crates/core/schema/catalog.sql` changes with it.
- **Core (`server/crates/core`):** a new domain-agnostic goal module: record,
  claim with `FOR UPDATE SKIP LOCKED`, carry out, recover at start. Ingest
  records the goal in the Asset's transaction. `run_operator` takes the goal
  and records a fixed reason, with no path, when it cannot open a stored
  object.
- **Server (`server/crates/server`):** `assets.rs` no longer runs Operators
  in the upload; the server names the goal's Operators and starts the
  worker after startup recovery, in `main.rs`. The preview slot stays.
- **Web (`web/src`):** `entry.ts`, `Library.tsx`, `AssetPage.tsx` and their
  tests and styles; `DESIGN.md` gains the state line rules. No new token.
- **Tests:** server tests that read facets or a preview right after a 201
  must wait for the goal to settle. The e2e upload test changes the same
  way.
- **APIs:** additive fields on `GET /api/assets`, `GET /api/assets/{id}`
  and the upload's 201 and 409 bodies. The 201 body's `preview_url` is now
  always `null`.

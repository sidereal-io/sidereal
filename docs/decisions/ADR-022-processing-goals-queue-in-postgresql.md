---
id: adrs-adr022
date: 2026-12-15
status: accepted
title: 'ADR-022: Processing Goals Wait in PostgreSQL and Recover at Start'
description: Architecture decision record (ADR) for keeping processing goals as PostgreSQL rows that one in-process worker claims, with a start step that runs again every goal not satisfied, on the rule of one server process per database.
---

# ADR-022: Processing Goals Wait in PostgreSQL and Recover at Start

## Context

Sidereal runs Operators over each uploaded image: today a file-size, a
header and a preview run. A preview of a large TIFF can take a minute, so
the upload must answer before the runs, and the work must survive a server
that stops at any moment. [ADR-006](ADR-006-rule-engine-deferral.md)
already chose processing goals, which record an outcome that must become
true for one Asset version, and reconciliation at start. It left open
where goals wait and what carries them out. Sidereal is self-hosted on one
box, with PostgreSQL as its only database, and an install should need no
extra service.

## Decision

Each goal is a row in a `processing_goals` table, with its state and the
messages of the runs that failed. One worker task inside the server process
claims a `pending` goal with `UPDATE … WHERE id = (SELECT … FOR UPDATE SKIP
LOCKED LIMIT 1)`, commits that claim at once and carries the goal out. At
each start, before it answers requests, the server records every run left
`running` as failed, gives a goal to each original's version that has none,
and sets every goal that is not `satisfied` back to `pending`. A server
with no managed storage cannot carry out goals, so it sets each of those
goals to `blocked` instead. This start step assumes one server process per
database.

## Consequences

- Goals and runs commit in the same database as the Assets, so a goal is
  recorded in the transaction that creates its Asset, and a backup holds
  both.
- An install needs no broker, and an operator has one service fewer to run
  and secure.
- A restart is the recovery: no goal stays stuck across one, and a run left
  `running` gets a final outcome.
- Two server processes over one database are not safe. The second one's
  start step would mark the first one's live runs failed. Running more than
  one server needs a lease per run, such as a process id with a heartbeat,
  before it is allowed.
- Work found missing between starts waits for the next start; there is no
  periodic sweep yet.
- Claiming by `SKIP LOCKED` lets a later worker pool take goals in parallel
  without changing the table.

## Alternatives Considered

### Alternative 1: An external broker, such as Redis or RabbitMQ
- **Pros**: mature retries, visibility timeouts and many consumers.
- **Cons**: one more service to install, secure and back up; a goal and its
  Asset would commit in two systems, so a crash between them loses one.
- **Why not**: Sidereal runs on one home server, and the goal must commit
  with its Asset.

### Alternative 2: In-memory work, re-derived from run history at start
- **Pros**: no new table; start recomputes what is missing.
- **Cons**: `pending` and `blocked` have no run to derive from, and nothing
  holds the state or the messages that the Library and the asset page show.
- **Why not**: the state must be visible and survive a restart.

### Alternative 3: A transaction held open for each run
- **Pros**: a crash releases the row lock by itself, so no start step is
  needed to free a claimed goal.
- **Cons**: a preview run holds a connection and an open transaction for up
  to two minutes, and a run's own commits would need a second connection.
- **Why not**: long open transactions block PostgreSQL's cleanup and use up
  the connection pool.

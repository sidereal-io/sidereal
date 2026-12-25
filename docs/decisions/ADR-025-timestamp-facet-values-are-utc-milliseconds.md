---
id: adrs-adr025
date: 2026-12-24
status: accepted
title: 'ADR-025: Timestamp Facet Values Are UTC Milliseconds Stored as RFC 3339 Text'
description: Architecture decision record (ADR) for how a timestamp facet value is represented. A plugin proposes it as a checked count of milliseconds since 1970 in UTC, core stores it as one fixed-width RFC 3339 text form in the facet value's JSONB column, and the API returns the same text.
---

# ADR-025: Timestamp Facet Values Are UTC Milliseconds Stored as RFC 3339 Text

## Context

A facet is a typed, named fact about an Asset or an Asset version. Plugins
propose facet values through the public plugin contract, and core checks
and stores them. Each stored value is one row whose value sits in a JSONB
column, and the schema row names the value's type as text that core
checks ([ADR-017](ADR-017-facet-value-rows.md)). Counts and decimals are
JSON numbers.

Some facts are instants, such as when a camera started an exposure. An
astronomy frame records it as text, such as `2026-12-19T21:04:33.12`,
with no time zone and with any number of fraction digits. Grouping frames
into nights and sessions later sorts and compares these instants.

The way an instant is represented shows up in three places that are hard
to change together later: the type a plugin proposes, the JSON stored in
every row, and the JSON the API returns to clients. The plugin contract
has no dependencies, and a first-party pack may depend only on the
contract.

## Decision

A timestamp facet value is one instant in UTC, to the millisecond, from
year 1 to year 9999, with no leap second. In the plugin contract it is a
`Timestamp` type that holds milliseconds since 1970-01-01 00:00:00 UTC and
can be made only from a date and time that exists in that range. Core
stores it, and the API returns it, as the JSON string
`YYYY-MM-DDThh:mm:ss.sssZ`: RFC 3339 in UTC, with four year digits and
exactly three fraction digits.

## Consequences

- On the write path, no layer after the plugin checks a calendar date
  again: the contract type cannot hold 30 February or year 0. A reader of
  the JSON string, such as core's facet reader or an API client, still
  checks the text and its date, because the text crosses a trust boundary.
- The stored row and the API value are the same text, and a person can
  read a row directly.
- The text has a fixed width, so sorting it as text sorts it by time. An
  expression index on the text `(value #>> '{}')` can serve sorting and
  range queries later. A query can read it as a PostgreSQL `timestamptz`
  with `(value #>> '{}')::timestamptz`, but an index cannot use that cast,
  because it depends on the session's settings.
- Every client can parse RFC 3339 in UTC, and none needs to know a time
  zone to read it.
- An instant finer than a millisecond is cut to the millisecond, and an
  instant before year 1 or after year 9999 cannot be stored. A fact that
  needs either needs a different type.
- The contract carries its own calendar arithmetic, about 30 lines, which
  its tests own.
- A local time, or a time in another time scale such as TAI, must be
  turned into UTC by the plugin before it proposes it. The value keeps
  no record of the zone or scale it came from.

## Alternatives Considered

### Alternative 1: Milliseconds as a JSON number in the row and the API
- **Pros**: no text parsing; numeric comparison in JSONB with no cast.
- **Cons**: rows cannot be read by a person; every client must know the
  epoch and the unit; a client that formats it needs a time zone rule.
- **Why not**: the API would return a number that means nothing without
  documentation, and RFC 3339 text sorts just as well when it has a fixed
  width.

### Alternative 2: A `TIMESTAMPTZ` column beside the JSONB value
- **Pros**: PostgreSQL checks and indexes the instant natively.
- **Cons**: needs a migration, and a check that exactly one value column
  is set; queries must pick the column from the facet's type.
- **Why not**: ADR-017 keeps one JSONB value per row so that a new value
  type needs no migration, and a cast gives the same query power.

### Alternative 3: A date and time library type in the plugin contract
- **Pros**: calendar arithmetic and parsing come ready-made.
- **Cons**: every plugin then depends on that library's types and
  release cycle, through the public contract.
- **Why not**: the contract has no dependencies today, and the checks it
  needs fit in a few dozen lines.

### Alternative 4: The text exactly as the source wrote it
- **Pros**: keeps every digit and the source's own form.
- **Cons**: the same instant can be written many ways, so values do not
  compare or sort, and every client parses every form.
- **Why not**: sorting and comparing instants is why the type exists.

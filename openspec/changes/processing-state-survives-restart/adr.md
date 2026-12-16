<!-- Plain language: Make each record link identify the decision so a reader can find its rationale. Keep this manifest separate from the records themselves. -->

# ADR Review Manifest

- Status: completed
- Review date: 2026-12-15

## Review Summary

ADR review completed for this change. Of the nine decisions in `design.md`,
decisions 1, 3 and 4 together form one durable fork: goals wait as
PostgreSQL rows that one in-process worker claims, and a start step runs
them again on the rule of one server process per database. Reversing it
would move every goal and break the one-process rule, so ADR-022 records
it. The other decisions are implementation choices that the code and the
specs record. Decision 2 keeps the goal's Operator list in the server until
packs can declare goals, which ADR-006 already foresees.

## In-Force ADRs Reviewed

- [ADR-001: Plugin boundary](../../../docs/decisions/ADR-001-plugin-boundary.md) — `plugin-abi` does not change; the goal plan stays in the server.
- [ADR-002: Core and domain pack split](../../../docs/decisions/ADR-002-core-domain-pack-split.md) — the goal module in `core` names no image Operator; the server supplies the plan.
- [ADR-004: Database engine and schema](../../../docs/decisions/ADR-004-database-engine-and-schema.md) — PostgreSQL only; the queue needs no other store.
- [ADR-006: Declarative processing and policy deferral](../../../docs/decisions/ADR-006-rule-engine-deferral.md) — this change builds its goals, states and start recovery; policies, selectors and the periodic sweep stay deferred.
- [ADR-008: Facets and write authority](../../../docs/decisions/ADR-008-facet-schema-and-write-authority.md) — core stays the only writer of facet values; a reused run's values stand.
- [ADR-018: Operator output as derived Assets](../../../docs/decisions/ADR-018-operator-output-as-derived-assets.md) — derived Assets get no goal.
- [ADR-019: Operators accept media types](../../../docs/decisions/ADR-019-operators-accept-media-types.md) — an Operator that does not accept a version counts as done for its goal.
- [ADR-020: Bound preview decoding in a child process](../../../docs/decisions/ADR-020-bound-preview-decoding-in-a-child-process.md) — the preview slot and deadline are unchanged; one worker runs one preview at a time.
- The remaining in-force records (ADR-003, ADR-005, ADR-007, ADR-009 to ADR-011, ADR-014 to ADR-017, ADR-021) were read and are not affected. ADR-012 is still proposed and ADR-013 is superseded by ADR-016, so neither is in force.

## New Durable ADRs Created

- [ADR-022: Processing goals wait in PostgreSQL and recover at start](../../../docs/decisions/ADR-022-processing-goals-queue-in-postgresql.md) — goals are rows claimed with `FOR UPDATE SKIP LOCKED` by one in-process worker, and each start runs again every goal not satisfied, with one server process per database.

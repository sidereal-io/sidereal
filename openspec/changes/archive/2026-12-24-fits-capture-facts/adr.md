# ADR Review Manifest

- Status: completed
- Review date: 2026-12-24

## Review Summary

ADR review completed for this change. Of design.md's eight decisions, one
qualifies: Decisions 2 and 4 together, how a timestamp facet value is
represented in the plugin contract, in stored rows and in the API. A later
reader could plausibly switch it to a JSON number or a separate column,
and that would mean changing every pack, rewriting stored values and
changing clients. The other decisions are local to one layer and cheap to
change: the text value in the contract (Decision 1), core's text bound,
which the spec owns (Decision 3), the header reading (Decisions 5 and 6),
the page's check and format (Decision 7) and the test builders
(Decision 8). A text value as a JSON string has no viable alternative.

## In-Force ADRs Reviewed

- [ADR-001 — Plugin contract and execution profiles](../../../docs/decisions/ADR-001-plugin-boundary.md): the text and timestamp types are part of the one semantic contract every plugin uses.
- [ADR-002 — Core and domain pack split](../../../docs/decisions/ADR-002-core-domain-pack-split.md): FITS keyword reading and the five facet schemas live in `packs/astro`; core learns only the domain-free types and the text bound.
- [ADR-004 — Database engine and schema](../../../docs/decisions/ADR-004-database-engine-and-schema.md): PostgreSQL and sqlx stay; ADR-017 replaced its rule on where facets live.
- [ADR-007 — Security and plugin trust](../../../docs/decisions/ADR-007-security-and-plugin-trust.md): core bounds text from every Operator, because a frame's header is untrusted input and later plugins may be untrusted code.
- [ADR-008 — Facet schema and write authority](../../../docs/decisions/ADR-008-facet-schema-and-write-authority.md): the astro pack owns the five `astro.fits.*` schemas; one facet per fact.
- [ADR-017 — Facet values as rows with a JSONB value](../../../docs/decisions/ADR-017-facet-value-rows.md): the new value types need no migration; core checks the type.
- [ADR-019 — Operators accept media types](../../../docs/decisions/ADR-019-operators-accept-media-types.md): `astro.read-header` still accepts only `image/fits`.
- [ADR-022 — Processing goals queue in PostgreSQL](../../../docs/decisions/ADR-022-processing-goals-queue-in-postgresql.md): the goal and its Operator list do not change.
- [ADR-024 — Decimal facet values are doubles stored as JSON numbers](../../../docs/decisions/ADR-024-decimal-facet-values-are-doubles.md): decimals keep their form; the new types follow its rule that the stored JSON and the API value are the same.
- ADR-003, ADR-005, ADR-006, ADR-009 to ADR-011, ADR-014 to ADR-016, ADR-018, ADR-020, ADR-021 and ADR-023 were read and do not bear on this change. ADR-012 is proposed and ADR-013 is superseded.

## New Durable ADRs Created

- [ADR-025 — Timestamp facet values are UTC milliseconds stored as RFC 3339 text](../../../docs/decisions/ADR-025-timestamp-facet-values-are-utc-milliseconds.md): design.md Decisions 2 and 4.

# ADR Review Manifest

- Status: completed
- Review date: 2026-12-19

## Review Summary

ADR review completed for this change. Of design.md's eight decisions, one
qualifies: Decision 1, how a decimal facet value is represented in the
plugin contract, in stored rows and in the API. A later reader could
plausibly switch it to exact decimal text, and that would mean changing
every pack, rewriting stored values and changing clients. The other
decisions are local to one layer and cheap to change: the check rules,
the `type` field's name, the astro pack's header reading and the page's
format.

## In-Force ADRs Reviewed

- [ADR-001 — Plugin contract and execution profiles](../../../docs/decisions/ADR-001-plugin-boundary.md): the decimal type is part of the one semantic contract every plugin uses.
- [ADR-002 — Core and domain pack split](../../../docs/decisions/ADR-002-core-domain-pack-split.md): FITS keyword reading and the four facet schemas live in `packs/astro`; core learns only the domain-free decimal type.
- [ADR-004 — Database engine and schema](../../../docs/decisions/ADR-004-database-engine-and-schema.md): PostgreSQL and sqlx stay; ADR-017 replaced its rule on where facets live.
- [ADR-007 — Security and plugin trust](../../../docs/decisions/ADR-007-security-and-plugin-trust.md): the astro pack is compiled-in, first-party code, so its `writes()` list is its grant.
- [ADR-008 — Facet schema and write authority](../../../docs/decisions/ADR-008-facet-schema-and-write-authority.md): the astro pack owns the four `astro.fits.*` schemas; one facet per fact.
- [ADR-017 — Facet values as rows with a JSONB value](../../../docs/decisions/ADR-017-facet-value-rows.md): a new value type needs no migration; core checks the type.
- [ADR-019 — Operators accept media types](../../../docs/decisions/ADR-019-operators-accept-media-types.md): `astro.read-header` still accepts only `image/fits`.
- [ADR-022 — Processing goals queue in PostgreSQL](../../../docs/decisions/ADR-022-processing-goals-queue-in-postgresql.md): the goal and its Operator list do not change.
- ADR-003, ADR-005, ADR-006, ADR-009 to ADR-011, ADR-014 to ADR-016, ADR-018, ADR-020, ADR-021 and ADR-023 were read and do not bear on this change. ADR-012 is proposed and ADR-013 is superseded.

## New Durable ADRs Created

- [ADR-024 — Decimal facet values are doubles stored as JSON numbers](../../../docs/decisions/ADR-024-decimal-facet-values-are-doubles.md): design.md Decision 1.

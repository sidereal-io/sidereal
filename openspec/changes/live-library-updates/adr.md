<!-- Plain language: Make each record link identify the decision so a reader can find its rationale. Keep this manifest separate from the records themselves. -->

# ADR Review Manifest

- Status: completed
- Review date: 2026-12-15

## Review Summary

ADR review completed for this change. Each decision in design.md was tested
against two questions: could someone reading only the code reverse it
without knowing why, and would that be costly?

- Decision 1, the in-process broadcast channel, rests on ADR-022's rule of
  one server process per database. A later move to several processes must
  revisit that rule first, and the channel lives in one module, so swapping
  it for PostgreSQL `LISTEN`/`NOTIFY` stays cheap.
- Decision 2, one reading task fed by a queue that no caller waits on,
  with a 5-second deadline from each request, and decisions 3 to 6 are
  recoverable from the code and its comments, and cheap to change.
- The message's form, and the 1011 close for a socket that misses a
  message, are requirements that the specs own, not forks between
  approaches.

## In-Force ADRs Reviewed

- [ADR-001: Plugin boundary](../../../docs/decisions/ADR-001-plugin-boundary.md)
- [ADR-002: Core and domain pack split](../../../docs/decisions/ADR-002-core-domain-pack-split.md)
- [ADR-003: Asset identity and content revisions](../../../docs/decisions/ADR-003-asset-identity-and-content-revisions.md)
- [ADR-004: Database engine and schema](../../../docs/decisions/ADR-004-database-engine-and-schema.md)
- [ADR-005: Visual design system](../../../docs/decisions/ADR-005-visual-design-system.md)
- [ADR-006: Rule engine deferral](../../../docs/decisions/ADR-006-rule-engine-deferral.md)
- [ADR-007: Security and plugin trust](../../../docs/decisions/ADR-007-security-and-plugin-trust.md)
- [ADR-008: Facet schema and write authority](../../../docs/decisions/ADR-008-facet-schema-and-write-authority.md)
- [ADR-009: Backend language](../../../docs/decisions/ADR-009-backend-language.md)
- [ADR-010: Migration strategy](../../../docs/decisions/ADR-010-migration-strategy.md)
- [ADR-011: Storage tree layout](../../../docs/decisions/ADR-011-storage-tree-layout.md)
- [ADR-014: Managed storage identity](../../../docs/decisions/ADR-014-managed-storage-identity.md)
- [ADR-015: Opaque database sessions](../../../docs/decisions/ADR-015-opaque-database-sessions.md)
- [ADR-016: Development environment with mise](../../../docs/decisions/ADR-016-development-environment-with-mise.md)
- [ADR-017: Facet value rows](../../../docs/decisions/ADR-017-facet-value-rows.md)
- [ADR-018: Operator output as derived Assets](../../../docs/decisions/ADR-018-operator-output-as-derived-assets.md)
- [ADR-019: Operators accept media types](../../../docs/decisions/ADR-019-operators-accept-media-types.md)
- [ADR-020: Bound preview decoding in a child process](../../../docs/decisions/ADR-020-bound-preview-decoding-in-a-child-process.md)
- [ADR-021: Settings in a TOML config file](../../../docs/decisions/ADR-021-settings-in-a-toml-config-file.md)
- [ADR-022: Processing goals wait in PostgreSQL and recover at start](../../../docs/decisions/ADR-022-processing-goals-queue-in-postgresql.md)

ADR-012 is Proposed and ADR-013 is superseded by ADR-016, so neither is in
force.

## New Durable ADRs Created

- None - no major durable architectural decisions were introduced.

# ADR Review Manifest

- Status: completed
- Review date: 2026-12-24

## Review Summary

ADR review completed for this change. Of design.md's decisions, only
decision 1, where the shared preview contract lives, is a costly fork. It
gets a new record with status Proposed, so that the pull request can
debate it before it is accepted. Decision 2 (how the helper finds a
decoder) is the mechanism of that record and has no separate fork. The
other decisions can be changed from the code alone.

## In-Force ADRs Reviewed

- [ADR-001: Plugin Contract and Execution Profiles](../../../docs/decisions/ADR-001-plugin-boundary.md)
- [ADR-002: Core / Domain-Pack Seam](../../../docs/decisions/ADR-002-core-domain-pack-split.md)
- [ADR-003: Asset Identity and Content Revisions](../../../docs/decisions/ADR-003-asset-identity-and-content-revisions.md)
- [ADR-004: Database Engine and Schema Strategy](../../../docs/decisions/ADR-004-database-engine-and-schema.md)
- [ADR-005: v2 Visual Design System](../../../docs/decisions/ADR-005-visual-design-system.md)
- [ADR-006: Declarative Processing, Selectors, and Policy Deferral](../../../docs/decisions/ADR-006-rule-engine-deferral.md)
- [ADR-007: Security and Plugin Trust Model](../../../docs/decisions/ADR-007-security-and-plugin-trust.md)
- [ADR-008: Metadata Envelope, Facets, and Write Authority](../../../docs/decisions/ADR-008-facet-schema-and-write-authority.md)
- [ADR-009: Backend Language and Runtime](../../../docs/decisions/ADR-009-backend-language.md)
- [ADR-010: Migration Strategy](../../../docs/decisions/ADR-010-migration-strategy.md)
- [ADR-011: Storage Tree Layout and Cross-Filesystem Moves](../../../docs/decisions/ADR-011-storage-tree-layout.md)
- [ADR-014: Managed Storage Identity](../../../docs/decisions/ADR-014-managed-storage-identity.md)
- [ADR-015: Opaque Database-Backed Sessions](../../../docs/decisions/ADR-015-opaque-database-sessions.md)
- [ADR-016: Development Environment with mise](../../../docs/decisions/ADR-016-development-environment-with-mise.md)
- [ADR-017: Facet Values as Rows with a JSONB Value](../../../docs/decisions/ADR-017-facet-value-rows.md)
- [ADR-018: Operator Output Becomes a Derived Asset Linked by Lineage](../../../docs/decisions/ADR-018-operator-output-as-derived-assets.md)
- [ADR-019: Operators Declare the Media Types They Accept](../../../docs/decisions/ADR-019-operators-accept-media-types.md)
- [ADR-020: Bound Preview Decoding in a Child Process](../../../docs/decisions/ADR-020-bound-preview-decoding-in-a-child-process.md)
- [ADR-021: Settings in a TOML Config File](../../../docs/decisions/ADR-021-settings-in-a-toml-config-file.md)
- [ADR-022: Processing Goals Wait in PostgreSQL and Recover at Start](../../../docs/decisions/ADR-022-processing-goals-queue-in-postgresql.md)
- [ADR-023: A File Goes to the First Source That Accepts It](../../../docs/decisions/ADR-023-first-source-that-accepts-a-file.md)
- [ADR-024: Decimal Facet Values Are Doubles Stored as JSON Numbers](../../../docs/decisions/ADR-024-decimal-facet-values-are-doubles.md)
- [ADR-025: Timestamp Facet Values Are UTC Milliseconds Stored as RFC 3339 Text](../../../docs/decisions/ADR-025-timestamp-facet-values-are-utc-milliseconds.md)

ADR-012 (Proposed) and ADR-013 (superseded by ADR-016) were read for
context and are not in force.

## New Durable ADRs Created

- [ADR-026: Packs Decode Previews Through a Plugin-Contract Trait, and the Helper Writes Every JPEG](../../../docs/decisions/ADR-026-preview-decoders-share-one-jpeg-writer.md),
  status Proposed. It builds on ADR-020.

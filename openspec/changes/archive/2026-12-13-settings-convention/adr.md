<!-- Plain language: Make each record link identify the decision so a reader can find its rationale. Keep this manifest separate from the records themselves. -->

# ADR Review Manifest

- Status: completed
- Review date: 2026-12-13

## Review Summary

ADR review completed for this change. Of design.md's decisions, only D-6, the naming scheme itself, passes the test: an engineer could add a setting in another style without knowing why, and once `main` releases, any rename breaks every install. D-1 to D-5 are implementation choices that the code shows and that cost little to change.

ADR-007 and ADR-011 name the old setting names `SIDEREAL_TRUSTED_PROXIES` and `STORAGE_ROOT`. Their decisions stand. The build updates only those names.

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
- [ADR-010: Migration Strategy — Clean Break with a One-Way Importer](../../../docs/decisions/ADR-010-migration-strategy.md)
- [ADR-011: Storage Tree Layout and Cross-Filesystem Moves](../../../docs/decisions/ADR-011-storage-tree-layout.md)
- [ADR-012: Embedded Scripting Engine](../../../docs/decisions/ADR-012-embedded-scripting-engine.md) (proposed)
- [ADR-014: Managed Storage Identity](../../../docs/decisions/ADR-014-managed-storage-identity.md)
- [ADR-015: Opaque Database-Backed Sessions](../../../docs/decisions/ADR-015-opaque-database-sessions.md)
- [ADR-016: Development Environment with mise](../../../docs/decisions/ADR-016-development-environment-with-mise.md)
- [ADR-017: Facet Values as Rows with a JSONB Value](../../../docs/decisions/ADR-017-facet-value-rows.md)
- [ADR-018: Operator Output Becomes a Derived Asset Linked by Lineage](../../../docs/decisions/ADR-018-operator-output-as-derived-assets.md)
- [ADR-019: Operators Declare the Media Types They Accept](../../../docs/decisions/ADR-019-operators-accept-media-types.md)
- [ADR-020: Bound Preview Decoding in a Child Process](../../../docs/decisions/ADR-020-bound-preview-decoding-in-a-child-process.md)

## New Durable ADRs Created

- [ADR-021: Setting Names Follow One Section Scheme](../../../docs/decisions/ADR-021-setting-names.md) — design.md D-6.

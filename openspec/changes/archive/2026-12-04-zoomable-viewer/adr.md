<!-- Plain language: Make each record link identify the decision so a reader can find its rationale. Keep this manifest separate from the records themselves. -->

# ADR Review Manifest

- Status: completed
- Review date: 2026-12-04

## Review Summary

ADR review completed for this change. Each decision in `design.md` is
client-side, inside one web component, and cheap to change later: it adds no
contract, stored data or API. Its one new dependency, OpenSeadragon, sits
behind one renderer module, and the user chose it for now, accepting a later
switch of renderer (brainstorm D18). No decision qualifies for a new record.

## In-Force ADRs Reviewed

These records bear on this change, and the change follows them:

- [ADR-005: v2 Visual Design System](../../../docs/decisions/ADR-005-visual-design-system.md):
  the image viewer's look goes into `DESIGN.md` first, uses only its tokens,
  keeps square image corners, and copies nothing visual from v0.10.x.
- [ADR-010: Migration Strategy](../../../docs/decisions/ADR-010-migration-strategy.md):
  the v0.x app's Expand behaviour is an example of intent only; none of its
  code is reused.
- [ADR-018: Operator Output Becomes a Derived Asset Linked by Lineage](../../../docs/decisions/ADR-018-operator-output-as-derived-assets.md):
  the viewer shows the preview, a derived asset, as the asset page does.

These in-force records were read and do not bear on a web-only change:
[ADR-001](../../../docs/decisions/ADR-001-plugin-boundary.md),
[ADR-002](../../../docs/decisions/ADR-002-core-domain-pack-split.md),
[ADR-003](../../../docs/decisions/ADR-003-asset-identity-and-content-revisions.md),
[ADR-004](../../../docs/decisions/ADR-004-database-engine-and-schema.md),
[ADR-006](../../../docs/decisions/ADR-006-rule-engine-deferral.md),
[ADR-007](../../../docs/decisions/ADR-007-security-and-plugin-trust.md),
[ADR-008](../../../docs/decisions/ADR-008-facet-schema-and-write-authority.md),
[ADR-009](../../../docs/decisions/ADR-009-backend-language.md),
[ADR-011](../../../docs/decisions/ADR-011-storage-tree-layout.md),
[ADR-014](../../../docs/decisions/ADR-014-managed-storage-identity.md),
[ADR-015](../../../docs/decisions/ADR-015-opaque-database-sessions.md),
[ADR-016](../../../docs/decisions/ADR-016-development-environment-with-mise.md),
[ADR-017](../../../docs/decisions/ADR-017-facet-value-rows.md),
[ADR-019](../../../docs/decisions/ADR-019-operators-accept-media-types.md) and
[ADR-020](../../../docs/decisions/ADR-020-bound-preview-decoding-in-a-child-process.md).

## New Durable ADRs Created

- None - no major durable architectural decisions were introduced. The
  modal dialog, the OpenSeadragon renderer, the geometry module and the
  input handling can each be replaced inside the web app without a change
  to any spec, API or stored data.

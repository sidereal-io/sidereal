<!-- Plain language: Make each record link identify the decision so a reader can find its rationale. Keep this manifest separate from the records themselves. -->

# ADR Review Manifest

- Status: completed
- Review date: 2026-12-19

## Review Summary

ADR review completed for this change. The design's six decisions stay
inside the astro pack and the server's goal list, and each is cheap to
reverse. Who writes `image.width` and `image.height` was settled without a
contract change (brainstorm D4), so it needs no record.

## In-Force ADRs Reviewed

- [ADR-001 — Plugin boundary](../../../docs/decisions/ADR-001-plugin-boundary.md): the astro pack codes against `plugin-abi` only.
- [ADR-002 — Core and domain pack split](../../../docs/decisions/ADR-002-core-domain-pack-split.md): FITS header reading lives in `packs/astro`, not `core`.
- [ADR-007 — Security and plugin trust](../../../docs/decisions/ADR-007-security-and-plugin-trust.md): per-install grant approval is for installed plugins; a compiled-in pack is trusted first-party code.
- [ADR-008 — Facet schema and write authority](../../../docs/decisions/ADR-008-facet-schema-and-write-authority.md): the image pack owns the dimension schemas, and a second granted producer may write values under them.
- [ADR-019 — Operators accept media types](../../../docs/decisions/ADR-019-operators-accept-media-types.md): `astro.read-header` accepts only `image/fits`, so core never runs it over a PNG, JPEG or TIFF.
- [ADR-022 — Processing goals queue in PostgreSQL](../../../docs/decisions/ADR-022-processing-goals-queue-in-postgresql.md): the new Operator joins the existing `processed` goal; the queue does not change.

## New Durable ADRs Created

- None - no major durable architectural decisions were introduced.

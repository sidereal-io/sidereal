<!-- Plain language: Make each record link identify the decision so a reader can find its rationale. Keep this manifest separate from the records themselves. -->

# ADR Review Manifest

- Status: completed
- Review date: 2026-12-13

## Review Summary

ADR review completed for this change. Of the nine decisions in `design.md`, decision 9 qualifies: reading settings from a TOML file with references and environment overrides is costly to reverse once installs depend on it. The other decisions are implementation choices that the code and specs record, and changing them later touches only this repository.

## In-Force ADRs Reviewed

- [ADR-001: Plugin boundary](../../../docs/decisions/ADR-001-plugin-boundary.md) — the change stays in the `server` crate; `plugin-abi` does not change.
- [ADR-002: Core and domain pack split](../../../docs/decisions/ADR-002-core-domain-pack-split.md) — the loader lives in `server`, not `core`.
- [ADR-004: Database engine and schema](../../../docs/decisions/ADR-004-database-engine-and-schema.md) — PostgreSQL only; `database.url` keeps the same rules.
- [ADR-007: Security and plugin trust](../../../docs/decisions/ADR-007-security-and-plugin-trust.md) — secrets must not leak through errors or logs. Its 2026-11-02 amendment named `SIDEREAL_TRUSTED_PROXIES`; a 2026-12-13 amendment, written by this change, moves that setting to `http.trusted_proxies` and keeps the trust rule unchanged.
- [ADR-014: Managed storage identity](../../../docs/decisions/ADR-014-managed-storage-identity.md) — `storage.root` keeps the pairing and overlap checks.
- [ADR-016: Development environment with mise](../../../docs/decisions/ADR-016-development-environment-with-mise.md) — dev tasks write their own config file.
- [ADR-020: Bound preview decoding in a child process](../../../docs/decisions/ADR-020-bound-preview-decoding-in-a-child-process.md) — the preview worker reads no settings and does not change.
- The remaining in-force records (ADR-003, ADR-005, ADR-006, ADR-008 to ADR-011, ADR-015, ADR-017 to ADR-019) were read and are not affected. ADR-012 is still proposed and ADR-013 is superseded by ADR-016, so neither is in force.

## New Durable ADRs Created

- [ADR-021: Settings in a TOML config file](../../../docs/decisions/ADR-021-settings-in-a-toml-config-file.md) — settings come from `sidereal.toml`, with `${VAR}` and `${file:/path}` references and `SIDEREAL_<SECTION>_<KEY>` overrides that win over the file.

<!-- Plain language: Lead with the problem and resulting behavior. Give a reader enough context to decide whether the scope solves that problem. Keep the required headings. -->

## Why

Sam configures a Sidereal instance through environment variables under mixed names (`DATABASE_URL`, `STORAGE_ROOT`, `SIDEREAL_TRUSTED_PROXIES`), and the environment is a poor home for them. `DATABASE_URL` carries the database password into `docker inspect`, `/proc/<pid>/environ` and every child process. Lists are comma-separated strings. A systemd install expects a file. `main` has not released, so moving to a file costs nothing now, and after the first release every install would have to move.

## What Changes

- **BREAKING** The server and `siderealctl` read their settings from one TOML config file, `sidereal.toml`, with the sections `[http]`, `[database]` and `[storage]` and the eight keys agreed on #572 (D5). They read it from `/etc/sidereal/sidereal.toml`, or from the path a new `--config <path>` flag gives (D1). The preview worker reads no settings, so it gets no flag and does not change.
- **BREAKING** A missing config file always stops start-up, with an error that names the path (D2). An unknown section or key also stops start-up, and the error names the key but never its value (D8).
- New: a string value can hold a reference, `${VAR}` for an environment variable or `${file:/path}` for a file such as a Docker secret. `$${` writes a literal `${` (D3). A missing variable or file stops start-up, and the error names it but never shows a value.
- New: an environment variable can override any setting, Backstage-style, so the file is no longer the only source (D6). The design proposes the variable names and which source wins.
- `http.allowed_origins` and `http.trusted_proxies` become TOML arrays. Each item is checked as it is today (D7).
- **BREAKING** The server stops reading `DATABASE_URL`, `WEB_ROOT`, `STORAGE_ROOT`, `PORT`, the two database timeouts, `SIDEREAL_TRUSTED_PROXIES` and `SIDEREAL_ALLOWED_ORIGINS`. It ignores them when they are still set, unless the file references one (D4). `PGSSLROOTCERT`, `PGSSLCERT` and `PGSSLKEY` stay libpq's own inputs.
- **BREAKING** The Compose host settings become `SIDEREAL_HOST_PORT`, `SIDEREAL_HOST_BIND_ADDRESS`, `SIDEREAL_HOST_STORAGE_PATH`, `SIDEREAL_HOST_DATABASE_PATH` and `SIDEREAL_HOST_DATABASE_TLS_PATH`. Only Compose reads them.
- New: the repo tracks `sidereal.example.toml`, and the image ships it as its default `/etc/sidereal/sidereal.toml`. Compose always mounts Sam's own `./sidereal.toml` read-only in its place (D12). Sam copies it from the example once, as they copy `.env`, and a bundled install then starts with no edits to it. Git ignores `sidereal.toml`. The only value Compose passes through the app's environment is the mode's password: `POSTGRES_PASSWORD` in bundled mode, which the default file references inside `database.url` (D9), or `DATABASE_PASSWORD` in external mode, which Sam's `database.url` references (D19). The password is still visible to anyone who can inspect the container. `.env` keeps only the two password variables, the `COMPOSE_*` names and the host settings, and must stay private (D21).
- New: an ADR records that settings come from a TOML file, how references and environment overrides work, and the section and key names.
- Fixes carried over from the #572 review: the compose-instance scenario expects 6 migrations, not 5; `scripts/dev-proxy-check.sh` and `scripts/e2e-runner-check.sh` start their servers with the new configuration and ignore settings the caller has exported.
- Updated in the same pull request: dev scripts, CI, `.env.example`, the Compose files, the `Dockerfile`, `docs/install.md`, `CONTRIBUTING.md`, the READMEs and the glossary (D10).
- Out of scope: new settings, layered or included config files, reloading the file while the server runs, and the database-timeout advice in the install guide (#573).

## Capabilities

### New Capabilities

- `settings`: where the config file is found, its sections and keys, the start-up errors for a missing file, an unknown key, a bad reference or a bad value, the reference syntax, environment overrides, the host settings, the names owned by other software, and where the settings are documented.

### Modified Capabilities

- `compose-instance`: the web root, port publishing, bind address, storage, database password and reverse-proxy requirements name the new settings, the default `sidereal.toml` and the `SIDEREAL_HOST_*` names. The migration-count scenario expects 6.
- `instance-access`: the trusted-proxy, allowed-origin and `siderealctl` requirements name `http.trusted_proxies`, `http.allowed_origins` and `database.url`, including the 400 body that today names `SIDEREAL_TRUSTED_PROXIES`, and `siderealctl` takes `--config`.
- `external-postgres`: external mode takes `database.url` from Sam's `sidereal.toml`, which references the password that `.env` keeps as `DATABASE_PASSWORD`, and the overrides require `SIDEREAL_HOST_STORAGE_PATH` and `SIDEREAL_HOST_DATABASE_TLS_PATH`.
- `managed-storage`: the storage and overlap requirements name `storage.root` and `http.web_root`.
- `postgres-foundation`: the server requires `database.url`, and the timeouts are `database.startup_timeout_seconds` and `database.migration_timeout_seconds`.
- `dev-commands`: `mise run dev`, the URL tasks, `instance-verify` and `mise run e2e` start the server with a config file and ignore settings the caller has exported.
- `ci`: the `e2e` job check looks for the new way the database URL reaches the server.
- `image-upload`: an upload with no `storage.root` fails as before.
- `security-events`: the forwarded-address scenario names `http.trusted_proxies`.
- `web-shell`: the dev proxy scenario sets the server's port through the new configuration.

## Impact

- Server: `server/crates/server/src/config.rs` (every `*_from_env` reader and its error text), `main.rs` (the port and the `--config` flag), `bin/siderealctl.rs` and `siderealctl/args.rs` (`--config`), the access layer's 400 body, error text in `server/crates/core/src/database/mod.rs` and `server/crates/core/src/storage.rs`, and the integration tests in `server/crates/server/tests/` that set settings.
- New dependencies in the `server` crate: a TOML parser and `serde` derive. No API, `plugin-abi`, pack or database change.
- Deployment: `Dockerfile` (ships `/etc/sidereal/sidereal.toml`, drops `PORT` and `WEB_ROOT`), `.dockerignore`, a new `sidereal.example.toml` at the repo root, `.gitignore`, every `compose*.yml`, `.env.example`.
- Tooling: `scripts/*.sh`, `server/scripts/db-fixture.sh`, `server/scripts/db-schema.sh`, `mise.toml`, `.github/workflows/ci.yml`.
- Docs: `docs/install.md`, `CONTRIBUTING.md`, `server/README.md`, `web/README.md`, `openspec/glossary.md`, and a new ADR in `docs/decisions/`.
- Every existing `.env` and every contributor's shell must change once. Nothing has released from `main`, so only contributors and test instances are affected.

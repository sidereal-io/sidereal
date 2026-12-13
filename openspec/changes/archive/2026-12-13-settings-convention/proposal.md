<!-- Plain language: Lead with the problem and resulting behavior. Give a reader enough context to decide whether the scope solves that problem. Keep the required headings. -->

## Why

Sam configures a Sidereal instance through names in `.env`, and today those names follow three styles: unprefixed (`DATABASE_URL`, `PORT`), prefixed and flat (`SIDEREAL_TRUSTED_PROXIES`), and Compose-only names that share the server's prefix but never reach it (`SIDEREAL_PORT`) (D1, D5). Renames cost nothing until `main` makes its first release; after that, each rename breaks every install. So one scheme has to be chosen and applied now, before each new story adds another style.

## What Changes

- **BREAKING** Every server setting gets a new name of the form `SIDEREAL_<SECTION>_<NAME>`, from the closed section list `http`, `database`, `storage` (D3, D4). For example, `PORT` becomes `SIDEREAL_HTTP_PORT` and `DATABASE_URL` becomes `SIDEREAL_DATABASE_URL`. `siderealctl` reads the same new database names.
- **BREAKING** Every Compose host setting moves into a reserved `host` section that the server never reads, for example `SIDEREAL_PORT` → `SIDEREAL_HOST_PORT` (D5).
- New: when an old name is still set, the server and `siderealctl` refuse to start, and the error names the old name and its new name. This covers old Compose host names too, which Compose passes into the app container for this check (D6).
- New: an ADR records the scheme. Settings come from the environment only for now. A later config file is allowed if its keys map one-to-one to env names, such as `SIDEREAL_HTTP_TRUSTED_PROXIES` ↔ `http.trusted_proxies` (D2). This change builds no config file.
- Unchanged and documented as exceptions: `POSTGRES_PASSWORD`, owned by the Postgres image, and `COMPOSE_FILE` and `COMPOSE_PROJECT_NAME`, owned by Docker Compose (D7, D8). Developer and test variables keep their names (D7).
- Updated together with the rename: `.env.example`, the Compose files, the `Dockerfile`, scripts, CI, `docs/install.md`, `CONTRIBUTING.md`, `server/README.md`, the specs that name a setting, and the glossary (D9).
- Out of scope: the config file itself, new settings, and any change to a setting's default or behaviour.

## Capabilities

### New Capabilities

- `settings`: the naming scheme every setting follows, the section list, the reserved `host` section, the named exceptions, the start-up refusal of old names, and where the scheme is documented.

### Modified Capabilities

- `compose-instance`: the web root, port publishing, bind address, storage and reverse-proxy requirements name the new settings (`SIDEREAL_HTTP_WEB_ROOT`, `SIDEREAL_HOST_PORT`, `SIDEREAL_HOST_BIND_ADDRESS`, `SIDEREAL_STORAGE_ROOT`, `SIDEREAL_HOST_STORAGE_PATH`, `SIDEREAL_HTTP_TRUSTED_PROXIES`, `SIDEREAL_HTTP_ALLOWED_ORIGINS`, `SIDEREAL_DATABASE_URL`).
- `instance-access`: the trusted-proxy, allowed-origin and `siderealctl` requirements name `SIDEREAL_HTTP_TRUSTED_PROXIES`, `SIDEREAL_HTTP_ALLOWED_ORIGINS` and `SIDEREAL_DATABASE_URL`, including the 400 body `untrusted proxy: set SIDEREAL_HTTP_TRUSTED_PROXIES`.
- `external-postgres`: external mode requires `SIDEREAL_DATABASE_URL`, and the overrides require `SIDEREAL_HOST_STORAGE_PATH` and `SIDEREAL_HOST_DATABASE_TLS_PATH`.
- `managed-storage`: storage and overlap requirements name `SIDEREAL_STORAGE_ROOT` and `SIDEREAL_HTTP_WEB_ROOT`.
- `postgres-foundation`: the server requires `SIDEREAL_DATABASE_URL`, and the timeouts are `SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS` and `SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS`.
- `dev-commands`: `mise run dev`, the URL tasks, `instance-verify` and `mise run e2e` name `SIDEREAL_DATABASE_URL`, `SIDEREAL_STORAGE_ROOT` and `SIDEREAL_HOST_PORT`.
- `ci`: the `e2e` job check looks for `SIDEREAL_DATABASE_URL`.
- `image-upload`: an upload with no `SIDEREAL_STORAGE_ROOT` fails as before.
- `security-events`: the forwarded-address scenario names `SIDEREAL_HTTP_TRUSTED_PROXIES`.
- `web-shell`: the dev proxy scenario starts the server with `SIDEREAL_HTTP_PORT`.

## Impact

- Server: `server/crates/server/src/config.rs` (every `from_env` reader and error text), `server/crates/server/src/main.rs` (`PORT`), `server/crates/server/src/bin/siderealctl.rs`, error text in `server/crates/core/src/database/mod.rs` and `server/crates/core/src/storage.rs`, and the server's integration tests that set settings.
- Deployment: `compose.yml`, `compose.app.yml`, `compose.external-db.yml`, `compose.database-tls.yml`, `compose.storage-bind.yml`, `compose.database-bind.yml`, `.env.example`, `Dockerfile`.
- Tooling: `scripts/*.sh`, `server/scripts/db-fixture.sh`, `server/scripts/db-schema.sh`, `mise.toml`, `.github/workflows/ci.yml`.
- Docs: `docs/install.md`, `CONTRIBUTING.md`, `server/README.md`, `web/README.md`, `openspec/glossary.md`, and a new ADR in `docs/decisions/`.
- Every existing `.env` must be edited once. Nothing has released from `main` yet, so only contributors and test instances are affected, and the start-up error tells each of them what to rename.
- No new dependency. No API or database change.

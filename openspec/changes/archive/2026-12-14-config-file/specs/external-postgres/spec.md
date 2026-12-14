<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## ADDED Requirements

### Requirement: External mode takes the connection URL from the config file

In external mode, Sam SHALL set the connection URL as `database.url` in `sidereal.toml`. The server SHALL use it exactly as written. Compose SHALL NOT require, read, forward or change it, so `docker compose config` accepts a missing URL. The server SHALL instead stop at start, before it serves HTTP, with an error that names `database.url`; when Sam kept the example file's URL, the error also names the unset `POSTGRES_PASSWORD`. No error or log line SHALL show the URL or its password.

#### Scenario: Compose resolves external mode without a URL

- **GIVEN** no `DATABASE_URL` and no `POSTGRES_PASSWORD` in the environment or `.env`
- **WHEN** Sam resolves the external entry with `docker compose config --format json`
- **THEN** the command exits successfully
- **AND** the output holds no `postgres://` URL

#### Scenario: Sam kept the example file's URL

- **GIVEN** external mode, and a `sidereal.toml` that is an unchanged copy of `sidereal.example.toml`
- **WHEN** Sam runs `docker compose up -d`
- **THEN** the `app` container exits with a non-zero status
- **AND** the output of `docker compose logs app` names `database.url` and `POSTGRES_PASSWORD`
- **AND** no app HTTP listener answers `/healthz`

#### Scenario: Sam set no URL

- **GIVEN** external mode, and a `sidereal.toml` that sets no `database.url`
- **WHEN** Sam runs `docker compose up -d`
- **THEN** the `app` container exits with a non-zero status
- **AND** the output of `docker compose logs app` names `database.url`

### Requirement: The external password stays in .env

Sam SHALL keep the external password in `.env` as `DATABASE_PASSWORD`, percent-encoded as the URL needs, and reference it as `${DATABASE_PASSWORD}` inside `database.url`. `sidereal.toml` then holds no secret and can stay readable by every local user, as the container's user 10001 needs.

#### Scenario: The external database rejects the password

- **GIVEN** external mode, a `.env` whose `DATABASE_PASSWORD` is a distinctive 64-character hex password that the external PostgreSQL service rejects, and a `sidereal.toml` whose `database.url` references `${DATABASE_PASSWORD}`
- **WHEN** Sam runs `docker compose up -d`
- **THEN** the `app` container exits with a non-zero status
- **AND** a line of the output of `docker compose logs --no-color --no-log-prefix app` starts with `database login rejected`
- **AND** that output contains neither the password nor `postgres://`

### Requirement: The external recipe mounts its own config file

Compose resolves `./sidereal.toml` against the checkout, so `mise run external-db-verify` SHALL mount its own scratch `sidereal.toml` at `/etc/sidereal/sidereal.toml` through an override file, and SHALL exit non-zero before the app starts unless that mount's source is its own file. It SHALL write that file with mode 644 and `${DATABASE_PASSWORD}` in place of the password, and keep its generated credentials only in its private `.env`.

#### Scenario: The recipe's config file holds no credential

- **GIVEN** the external verification recipe has written its scratch files
- **WHEN** it checks them before the app starts
- **THEN** its `sidereal.toml` has mode 644, can be read by user 10001 in the app container, and does not contain the generated password
- **AND** its `.env` holds the generated password as `DATABASE_PASSWORD` and is not readable by other users

#### Scenario: The recipe mounts its own config file

- **GIVEN** a `sidereal.toml` at the repo root that names another database
- **WHEN** the external verification recipe runs
- **THEN** before the app starts, the recipe confirms that the `app` volume whose target is `/etc/sidereal/sidereal.toml` has the recipe's own `sidereal.toml` as its source
- **AND** `docker inspect` of the verification `app` container shows that mount source

## MODIFIED Requirements

### Requirement: External mode starts only the app

The repo SHALL provide `compose.external-db.yml` as an alternative entry file to `compose.yml`.
Sam SHALL select it through `COMPOSE_FILE` or explicit `-f` arguments.
External mode SHALL NOT require `POSTGRES_PASSWORD`, define a database service, or declare a PostgreSQL data volume.
It SHALL use the image's readiness health check without a database service dependency and retain Compose 2.20 compatibility.

#### Scenario: Only external credentials are present

- **GIVEN** a `sidereal.toml` whose `database.url` names a valid external database and references `${DATABASE_PASSWORD}`, a `DATABASE_PASSWORD` in `.env`, and no `POSTGRES_PASSWORD`
- **WHEN** Sam resolves the external entry with `docker compose config`
- **THEN** the command exits successfully and the services list contains only `app`
- **AND** the volumes list contains only `storage`
- **AND** the app has no database service dependency

### Requirement: Both entries share one app definition

Both entries SHALL extend the shared app definition in `compose.app.yml`.
Except for the password variable (`POSTGRES_PASSWORD` in bundled mode, `DATABASE_PASSWORD` in external mode) and the bundled database dependency, their resolved app settings SHALL match.

#### Scenario: App settings match

- **WHEN** a tester resolves bundled and external configurations with valid settings
- **THEN** their complete app configurations match after excluding the `environment` block and the bundled database dependency
- **AND** the bundled `environment` holds only `POSTGRES_PASSWORD`, and the external one only `DATABASE_PASSWORD`

### Requirement: External mode permits the existing storage override

Sam SHALL be able to combine `compose.external-db.yml` with `compose.storage-bind.yml`, including when the TLS override is selected.
The storage override SHALL mount the selected host directory at `/var/lib/sidereal/storage` without creating a missing source directory.
External mode SHALL NOT use `compose.database-bind.yml` to manage the separate service's database files.
Combining that override with the external entry SHALL fail Compose configuration validation.

#### Scenario: Choose managed storage independently

- **GIVEN** a directory selected through `SIDEREAL_HOST_STORAGE_PATH`
- **WHEN** Sam resolves external mode with the storage and TLS overrides
- **THEN** the app's storage mount resolves to that host directory at `/var/lib/sidereal/storage`
- **AND** its bind settings disable source-directory creation
- **AND** the services list contains only `app`

#### Scenario: An external installation selects the bundled database bind override

- **WHEN** Sam resolves the external entry with `compose.database-bind.yml` and all required variables set
- **THEN** `docker compose config` exits unsuccessfully because the resulting `db` service has no image or build

### Requirement: Operators can mount database certificates read-only

The repo SHALL provide the optional override `compose.database-tls.yml`.
It SHALL require a nonempty `SIDEREAL_HOST_DATABASE_TLS_PATH` and mount that host directory read-only at `/etc/sidereal/postgres`.
It SHALL disable source-directory creation and refuse a missing host directory.
Without this override, the app SHALL NOT require a certificate directory setting.

#### Scenario: The certificate directory setting is missing or empty

- **WHEN** Sam resolves the TLS override with `SIDEREAL_HOST_DATABASE_TLS_PATH` unset or empty
- **THEN** `docker compose config` exits unsuccessfully and names `SIDEREAL_HOST_DATABASE_TLS_PATH`

#### Scenario: The host certificate directory is absent

- **WHEN** Sam starts with the TLS override and a nonexistent source directory
- **THEN** Compose fails and leaves that source directory absent
- **AND** no app container exists under that new Compose project

### Requirement: Certificate paths are container paths

Sam SHALL name certificate files using container-visible paths in the `sslrootcert`, `sslcert` and `sslkey` parameters of `database.url` in `sidereal.toml`.
`PGSSLROOTCERT`, `PGSSLCERT` and `PGSSLKEY` remain libpq's own inputs, not settings. Compose SHALL NOT pass them to the app.
The override SHALL NOT change the TLS mode, elevate privileges, or modify certificate permissions.

#### Scenario: A private CA is available to the app

- **GIVEN** a readable CA file in the selected host directory and a reachable PostgreSQL service with a matching certificate signed by that CA
- **WHEN** Sam starts external mode with the TLS override and `/etc/sidereal/postgres/ca.crt` in the `sslrootcert` parameter of `database.url`
- **THEN** the app reaches `/readyz` status 200 against the TLS-only service
- **AND** container inspection reports the selected directory mounted read-only at `/etc/sidereal/postgres`

### Requirement: The installation guide explains Compose configuration and ownership

`docs/install.md` SHALL explain entry-file selection, the host settings in `.env`, network access from the app container, and setting `database.url` in `sidereal.toml` with URL encoding and TOML quoting. It SHALL keep the password in `.env` as `DATABASE_PASSWORD`, show `${DATABASE_PASSWORD}` inside `database.url`, and say that shell exports override `.env`. It SHALL explain the optional certificate mount and container-visible paths in `database.url`.

#### Scenario: Select the external entry and its overrides

- **WHEN** Sam follows the guide to configure external mode with storage and TLS overrides
- **THEN** Compose resolves only the app service, the `sidereal.toml` mount, and the documented mount targets
- **AND** the app reaches readiness against the database named in `database.url`
- **AND** the guide identifies which resources the app project manages and which remain externally managed

### Requirement: Verification covers the Compose contract safely

The regular check gate and CI SHALL run daemon-free Compose configuration checks for the entry files, the config file mount, the variables Compose passes to the app, and the overrides.

#### Scenario: Configuration checks need no daemon

- **GIVEN** the Compose CLI and `jq`, with no reachable Docker daemon
- **WHEN** a tester runs `mise run check-compose`
- **THEN** configuration checks pass without creating containers, networks, or volumes

### Requirement: The deployment recipe uses only its own disposable resources

The external deployment recipe SHALL use generated credentials, isolated project names, locking, and scratch paths under `.workspace/`.
It SHALL write its own `sidereal.toml` under its scratch path.
It SHALL ignore operator connection URLs, passwords, Compose selections, certificate paths, and storage paths from the caller's environment, root `.env` and root `sidereal.toml`.
Cleanup SHALL remove only resources created by that verification run.

#### Scenario: Run with operator settings in the environment

- **GIVEN** operator connection URLs, a distinctive exported `DATABASE_PASSWORD`, Compose selections, certificate paths, and storage paths in the environment, root `.env` and root `sidereal.toml`
- **WHEN** the external verification recipe runs
- **THEN** no verification container uses those connection URLs or that password, or mounts those paths
- **AND** the recipe's own successful start still passes
- **AND** operator services, settings files, and data remain unchanged

## REMOVED Requirements

### Requirement: Compose requires and forwards the external connection URL

**Reason**: Compose no longer passes `DATABASE_URL` to the app, and the server no longer reads it. Sam sets the URL as `database.url` in `sidereal.toml`, so Compose cannot check it. The added requirement "External mode takes the connection URL from the config file" moves the missing-URL refusal to server start and keeps the rule that the URL is used unchanged.

**Migration**: Move the `DATABASE_URL` value from `.env` into `sidereal.toml` as `url = "..."` under `[database]`, keeping its percent-encoding, with its password replaced by `${DATABASE_PASSWORD}`. Put the password, still percent-encoded, in `.env` as `DATABASE_PASSWORD`, then delete the `DATABASE_URL` line from `.env`.

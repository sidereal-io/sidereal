# settings Specification

## Purpose

Every setting that Sam sets to configure a Sidereal instance follows one naming scheme, `SIDEREAL_<SECTION>_<NAME>`, so Sam can read each name as a section and a key, and a stale name from before the scheme stops the instance with a message that says what to rename.

## Requirements

### Requirement: Every server setting follows the section scheme

Every setting that the server or `siderealctl` reads from the environment SHALL be named `SIDEREAL_<SECTION>_<NAME>`, where `<SECTION>` is one of `HTTP`, `DATABASE` or `STORAGE`, and `<NAME>` is one or more words joined by single underscores.

#### Scenario: Every name read matches the scheme

- **WHEN** a reviewer lists every environment variable name that the `server` crate's non-test code passes to `std::env::var` or `std::env::var_os`, other than old names read only to refuse them
- **THEN** each name matches `^SIDEREAL_(HTTP|DATABASE|STORAGE)_[A-Z0-9]+(_[A-Z0-9]+)*$`
- **AND** the names are exactly the eight in "The server reads eight settings"

### Requirement: The server reads eight settings

The server and `siderealctl` SHALL read exactly these settings, besides the names in "Names owned by other software keep their names". Each SHALL keep the default, accepted values and behaviour it had under its old name.

- `SIDEREAL_HTTP_PORT`
- `SIDEREAL_HTTP_WEB_ROOT`
- `SIDEREAL_HTTP_ALLOWED_ORIGINS`
- `SIDEREAL_HTTP_TRUSTED_PROXIES`
- `SIDEREAL_DATABASE_URL`
- `SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS`
- `SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS`
- `SIDEREAL_STORAGE_ROOT`

#### Scenario: The port setting moves the listener

- **GIVEN** a prepared database and `SIDEREAL_DATABASE_URL` set to it
- **WHEN** a tester starts the server with `SIDEREAL_HTTP_PORT=5901`
- **THEN** stdout contains `sidereal-server listening on 0.0.0.0:5901`

#### Scenario: The port setting is unset

- **GIVEN** a prepared database and `SIDEREAL_DATABASE_URL` set to it
- **WHEN** a tester starts the server with `SIDEREAL_HTTP_PORT` unset
- **THEN** stdout contains `sidereal-server listening on 0.0.0.0:5000`

### Requirement: Host settings sit in a reserved section the server never reads

A host setting configures the Compose host, not the server. Each host setting SHALL be named `SIDEREAL_HOST_<NAME>`. The server and `siderealctl` SHALL NOT read any name that starts with `SIDEREAL_HOST_`, and Compose SHALL NOT pass a host setting into the `app` container.

#### Scenario: No host setting reaches the app

- **GIVEN** a `.env` file that sets `POSTGRES_PASSWORD=fixture` and all five host settings
- **WHEN** a tester runs `docker compose config --format json` with the three overrides that need them
- **THEN** the `app` service's environment holds no name that starts with `SIDEREAL_HOST_`

### Requirement: Compose reads five host settings

Compose SHALL read these host settings:

- `SIDEREAL_HOST_PORT`: the host port that publishes the app; default `5000`.
- `SIDEREAL_HOST_BIND_ADDRESS`: the host address that publishes the app; default `0.0.0.0`.
- `SIDEREAL_HOST_STORAGE_PATH`: the storage folder; required by `compose.storage-bind.yml`.
- `SIDEREAL_HOST_DATABASE_PATH`: the database folder; required by `compose.database-bind.yml`.
- `SIDEREAL_HOST_DATABASE_TLS_PATH`: the certificate folder; required by `compose.database-tls.yml`.

#### Scenario: The host port moves the published port

- **GIVEN** a `.env` file that sets `POSTGRES_PASSWORD=fixture` and `SIDEREAL_HOST_PORT=5080`
- **WHEN** a tester runs `docker compose config --format json`
- **THEN** the `app` service publishes container port 5000 on host port 5080

### Requirement: An old setting name stops the server at start

When an old name from "Each old name maps to one new name" has a nonempty value, the server and `siderealctl` SHALL exit with a non-zero status before they read any other setting or touch the database or storage. The message on stderr SHALL name each old name that is set, each with its new name, and SHALL NOT contain any of their values. An old name set to an empty value SHALL be ignored, as an unset name is.
`siderealctl --help` SHALL still print its help and exit 0.

#### Scenario: An old server name is still set

- **WHEN** a tester starts the server with `SIDEREAL_TRUSTED_PROXIES=172.18.0.1` and valid new settings
- **THEN** the process exits with a non-zero status without serving
- **AND** stderr contains `SIDEREAL_TRUSTED_PROXIES` and `SIDEREAL_HTTP_TRUSTED_PROXIES`
- **AND** stderr does not contain `172.18.0.1`

#### Scenario: Several old names are set

- **WHEN** a tester starts the server with `DATABASE_URL=postgres://sidereal:secret@db/sidereal` and `SIDEREAL_PORT=5080`
- **THEN** the process exits with a non-zero status without connecting to any database
- **AND** stderr names `DATABASE_URL` with `SIDEREAL_DATABASE_URL`, and `SIDEREAL_PORT` with `SIDEREAL_HOST_PORT`, in one message
- **AND** stderr does not contain `secret`

#### Scenario: siderealctl refuses an old name

- **WHEN** a script runs `siderealctl reset-admin-password` with `DATABASE_URL` set to a nonempty value
- **THEN** the command exits with a non-zero status, and stderr names `DATABASE_URL` and `SIDEREAL_DATABASE_URL`

#### Scenario: An empty old name is ignored

- **GIVEN** a prepared database and `SIDEREAL_DATABASE_URL` set to it
- **WHEN** a tester starts the server with `SIDEREAL_TRUSTED_PROXIES=` set to an empty value
- **THEN** stdout contains `sidereal-server listening on`

### Requirement: Each old name maps to one new name

Each name from before the scheme SHALL have exactly one new name, and the server's refusal SHALL name the pair from this requirement's scenario. The eight old server names map to the eight settings, and the five old Compose names map to the five host settings.

#### Scenario: Each old name is refused with its new name

- **WHEN** a tester starts the server with valid new settings and one old name from the table set to `x`, once per row
- **THEN** each run exits with a non-zero status, and stderr names the old name and the new name in that row

| Old name | New name |
|---|---|
| `PORT` | `SIDEREAL_HTTP_PORT` |
| `WEB_ROOT` | `SIDEREAL_HTTP_WEB_ROOT` |
| `SIDEREAL_ALLOWED_ORIGINS` | `SIDEREAL_HTTP_ALLOWED_ORIGINS` |
| `SIDEREAL_TRUSTED_PROXIES` | `SIDEREAL_HTTP_TRUSTED_PROXIES` |
| `DATABASE_URL` | `SIDEREAL_DATABASE_URL` |
| `DATABASE_STARTUP_TIMEOUT_SECONDS` | `SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS` |
| `DATABASE_MIGRATION_TIMEOUT_SECONDS` | `SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS` |
| `STORAGE_ROOT` | `SIDEREAL_STORAGE_ROOT` |
| `SIDEREAL_PORT` | `SIDEREAL_HOST_PORT` |
| `SIDEREAL_BIND_ADDRESS` | `SIDEREAL_HOST_BIND_ADDRESS` |
| `SIDEREAL_STORAGE_PATH` | `SIDEREAL_HOST_STORAGE_PATH` |
| `SIDEREAL_DATABASE_PATH` | `SIDEREAL_HOST_DATABASE_PATH` |
| `SIDEREAL_DATABASE_TLS_PATH` | `SIDEREAL_HOST_DATABASE_TLS_PATH` |

### Requirement: Compose tells the app which old names Sam still has in .env

The `app` service SHALL pass the five old Compose names, `SIDEREAL_ALLOWED_ORIGINS`, `SIDEREAL_TRUSTED_PROXIES` and `DATABASE_URL` into the container as presence markers, `NAME: ${NAME:+set}`. A name with a nonempty value in the shell or `.env` file SHALL arrive as `set`, and any other as empty, which the server ignores. No value of an old name, such as a host path or a database URL, SHALL reach the container.

#### Scenario: An old host name reaches the app as a marker

- **GIVEN** a `.env` file that sets `POSTGRES_PASSWORD=fixture`, `SIDEREAL_PORT=5080` and `SIDEREAL_STORAGE_PATH=/srv/photos`
- **WHEN** a tester runs `docker compose config --format json`
- **THEN** the `app` service's environment holds `SIDEREAL_PORT` and `SIDEREAL_STORAGE_PATH`, each with the value `set`
- **AND** no value in the `app` service's environment contains `5080` or `/srv/photos`

#### Scenario: No old name is set

- **GIVEN** a `.env` file that sets only `POSTGRES_PASSWORD=fixture`
- **WHEN** a tester runs `docker compose config --format json`
- **THEN** each of the eight old names in the `app` service's environment is absent or empty

### Requirement: A required host setting's Compose error names its old name

When Compose refuses a missing or empty required setting, its error SHALL name the new setting and the old name it replaces: `SIDEREAL_HOST_STORAGE_PATH` (formerly `SIDEREAL_STORAGE_PATH`), `SIDEREAL_HOST_DATABASE_PATH` (formerly `SIDEREAL_DATABASE_PATH`), `SIDEREAL_HOST_DATABASE_TLS_PATH` (formerly `SIDEREAL_DATABASE_TLS_PATH`) and, in external mode, `SIDEREAL_DATABASE_URL` (formerly `DATABASE_URL`).

#### Scenario: A bind override with only the old name

- **GIVEN** a `.env` file that sets `POSTGRES_PASSWORD=fixture` and `SIDEREAL_STORAGE_PATH` to an existing folder, and no `SIDEREAL_HOST_STORAGE_PATH`
- **WHEN** a tester runs `docker compose -f compose.yml -f compose.storage-bind.yml config`
- **THEN** the command exits unsuccessfully
- **AND** its error names `SIDEREAL_HOST_STORAGE_PATH` and `SIDEREAL_STORAGE_PATH`

#### Scenario: External mode with only the old URL name

- **GIVEN** a `.env` file that sets `DATABASE_URL` and no `SIDEREAL_DATABASE_URL`
- **WHEN** a tester runs `docker compose -f compose.external-db.yml config`
- **THEN** the command exits unsuccessfully
- **AND** its error names `SIDEREAL_DATABASE_URL` and `DATABASE_URL`

### Requirement: Names owned by other software keep their names

`POSTGRES_PASSWORD`, which the Postgres image reads, `COMPOSE_FILE` and `COMPOSE_PROJECT_NAME`, which Docker Compose reads, and `PGSSLROOTCERT`, `PGSSLCERT` and `PGSSLKEY`, which the PostgreSQL client library reads inside the server, SHALL keep their names. They are exceptions to the scheme.

#### Scenario: The bundled database password keeps its name

- **GIVEN** a `.env` file that sets `POSTGRES_PASSWORD=fixture`
- **WHEN** a tester runs `docker compose config --format json`
- **THEN** the `db` service's environment holds `POSTGRES_PASSWORD` with the value `fixture`
- **AND** the `app` service's `SIDEREAL_DATABASE_URL` contains `fixture`

### Requirement: The guide and the example file document the scheme

`docs/install.md` SHALL have a section whose heading contains `Settings`. That section SHALL:

- explain the scheme and the sections `http`, `database`, `storage` and `host`;
- list every setting and host setting, with its section, purpose and default;
- name the exceptions owned by other software;
- list each old name with its new name, and say that an instance refuses to start while an old name is set.

`.env.example` SHALL name no old name.

#### Scenario: The guide lists the settings

- **WHEN** a reviewer reads the `Settings` section of `docs/install.md`
- **THEN** it names each of the eight settings and the five host settings
- **AND** it names `POSTGRES_PASSWORD`, `COMPOSE_FILE`, `COMPOSE_PROJECT_NAME`, `PGSSLROOTCERT`, `PGSSLCERT` and `PGSSLKEY` as exceptions
- **AND** it holds a table of the thirteen old names, each beside its new name

#### Scenario: The example file uses only new names

- **WHEN** a reviewer runs `grep -En '(^|[^A-Z0-9_])(PORT|WEB_ROOT|STORAGE_ROOT|DATABASE_URL|DATABASE_STARTUP_TIMEOUT_SECONDS|DATABASE_MIGRATION_TIMEOUT_SECONDS|SIDEREAL_(PORT|BIND_ADDRESS|STORAGE_PATH|DATABASE_PATH|DATABASE_TLS_PATH|ALLOWED_ORIGINS|TRUSTED_PROXIES))=' .env.example`
- **THEN** it prints nothing and exits with status 1

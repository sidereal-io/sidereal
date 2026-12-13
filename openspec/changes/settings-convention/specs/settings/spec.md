## Purpose

Every setting that Sam sets to configure a Sidereal instance follows one naming scheme, `SIDEREAL_<SECTION>_<NAME>`, so Sam can read each name as a section and a key, and a stale name from before the scheme stops the instance with a message that says what to rename.

## ADDED Requirements

### Requirement: Every server setting follows the section scheme

Every setting that the server or `siderealctl` reads from the environment SHALL be named `SIDEREAL_<SECTION>_<NAME>`, where `<SECTION>` is one of `HTTP`, `DATABASE` or `STORAGE`, and `<NAME>` is one or more words joined by single underscores.
The server and `siderealctl` SHALL read exactly these settings:

| Setting | Section |
|---|---|
| `SIDEREAL_HTTP_PORT` | `http` |
| `SIDEREAL_HTTP_WEB_ROOT` | `http` |
| `SIDEREAL_HTTP_ALLOWED_ORIGINS` | `http` |
| `SIDEREAL_HTTP_TRUSTED_PROXIES` | `http` |
| `SIDEREAL_DATABASE_URL` | `database` |
| `SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS` | `database` |
| `SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS` | `database` |
| `SIDEREAL_STORAGE_ROOT` | `storage` |

Each setting SHALL keep the default, the accepted values and the behaviour it had under its old name.

#### Scenario: The port setting moves the listener

- **GIVEN** a prepared database and `SIDEREAL_DATABASE_URL` set to it
- **WHEN** a tester starts the server with `SIDEREAL_HTTP_PORT=5901`
- **THEN** stdout contains `sidereal-server listening on 0.0.0.0:5901`

#### Scenario: The port setting is unset

- **GIVEN** a prepared database and `SIDEREAL_DATABASE_URL` set to it
- **WHEN** a tester starts the server with `SIDEREAL_HTTP_PORT` unset
- **THEN** stdout contains `sidereal-server listening on 0.0.0.0:5000`

#### Scenario: Every name read matches the scheme

- **WHEN** a reviewer lists every environment variable name that the `server` crate's non-test code passes to `std::env::var` or `std::env::var_os`, other than old names read only to refuse them
- **THEN** each name matches `^SIDEREAL_(HTTP|DATABASE|STORAGE)_[A-Z0-9]+(_[A-Z0-9]+)*$`
- **AND** the names are exactly the eight in the table

### Requirement: Host settings sit in a reserved section the server never reads

A host setting configures the Compose host, not the server. Each host setting SHALL be named `SIDEREAL_HOST_<NAME>`. Compose SHALL read these host settings:

| Host setting | What it sets | Default |
|---|---|---|
| `SIDEREAL_HOST_PORT` | the host port that publishes the app | `5000` |
| `SIDEREAL_HOST_BIND_ADDRESS` | the host address that publishes the app | `0.0.0.0` |
| `SIDEREAL_HOST_STORAGE_PATH` | the host folder for managed storage, with `compose.storage-bind.yml` | none; required by that override |
| `SIDEREAL_HOST_DATABASE_PATH` | the host folder for the bundled database, with `compose.database-bind.yml` | none; required by that override |
| `SIDEREAL_HOST_DATABASE_TLS_PATH` | the host folder of database certificates, with `compose.database-tls.yml` | none; required by that override |

The server and `siderealctl` SHALL NOT read any name that starts with `SIDEREAL_HOST_`, and Compose SHALL NOT pass a host setting into the `app` container.

#### Scenario: The host port moves the published port

- **GIVEN** a `.env` file that sets `POSTGRES_PASSWORD=fixture` and `SIDEREAL_HOST_PORT=5080`
- **WHEN** a tester runs `docker compose config --format json`
- **THEN** the `app` service publishes container port 5000 on host port 5080
- **AND** the `app` service's environment holds no name that starts with `SIDEREAL_HOST_`

### Requirement: An old setting name stops the server at start

When any name in the table below is set to a nonempty value, the server and `siderealctl` SHALL exit with a non-zero status before they read any other setting or touch the database or storage. The message on stderr SHALL name each old name that is set, each with its new name, and SHALL NOT contain any of their values. An old name set to an empty value SHALL be ignored, as an unset name is.
`siderealctl --help` SHALL still print its help and exit 0.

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

### Requirement: Compose forwards old names that Sam may still have in .env

The `app` service SHALL forward each of these names from the shell or `.env` file into the container, when set, so that the server can refuse it: `SIDEREAL_PORT`, `SIDEREAL_BIND_ADDRESS`, `SIDEREAL_STORAGE_PATH`, `SIDEREAL_DATABASE_PATH`, `SIDEREAL_DATABASE_TLS_PATH`, `SIDEREAL_ALLOWED_ORIGINS`, `SIDEREAL_TRUSTED_PROXIES` and `DATABASE_URL`. A name that is unset SHALL stay unset in the container.

#### Scenario: An old host name reaches the app

- **GIVEN** a `.env` file that sets `POSTGRES_PASSWORD=fixture` and `SIDEREAL_PORT=5080`
- **WHEN** a tester runs `docker compose config --format json`
- **THEN** the `app` service's environment holds `SIDEREAL_PORT` with the value `5080`

#### Scenario: No old name is set

- **GIVEN** a `.env` file that sets only `POSTGRES_PASSWORD=fixture`
- **WHEN** a tester runs `docker compose config --format json`
- **THEN** the `app` service's environment holds none of the eight forwarded old names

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

`POSTGRES_PASSWORD`, which the Postgres image reads, and `COMPOSE_FILE` and `COMPOSE_PROJECT_NAME`, which Docker Compose reads, SHALL keep their names. They are exceptions to the scheme.

#### Scenario: The bundled database password keeps its name

- **GIVEN** a `.env` file that sets `POSTGRES_PASSWORD=fixture`
- **WHEN** a tester runs `docker compose config --format json`
- **THEN** the `db` service's environment holds `POSTGRES_PASSWORD` with the value `fixture`
- **AND** the `app` service's `SIDEREAL_DATABASE_URL` contains `fixture`

### Requirement: The guide and the example file document the scheme

`docs/install.md` SHALL have a section whose heading contains `Settings`. That section SHALL:

- explain the scheme `SIDEREAL_<SECTION>_<NAME>` and the sections `http`, `database`, `storage` and `host`;
- list every setting and every host setting, with its section, what it sets and its default;
- name `POSTGRES_PASSWORD`, `COMPOSE_FILE` and `COMPOSE_PROJECT_NAME` as exceptions owned by other software;
- list each old name with its new name, and say that an instance refuses to start while an old name is set.

`.env.example` SHALL name no old name from the table in "An old setting name stops the server at start".

#### Scenario: The guide lists the settings

- **WHEN** a reviewer reads the `Settings` section of `docs/install.md`
- **THEN** it names each of the eight settings and the five host settings
- **AND** it names `POSTGRES_PASSWORD`, `COMPOSE_FILE` and `COMPOSE_PROJECT_NAME` as exceptions
- **AND** it holds a table of the thirteen old names, each beside its new name

#### Scenario: The example file uses only new names

- **WHEN** a reviewer runs `grep -En '(^|[^A-Z0-9_])(PORT|WEB_ROOT|STORAGE_ROOT|DATABASE_URL|DATABASE_STARTUP_TIMEOUT_SECONDS|DATABASE_MIGRATION_TIMEOUT_SECONDS|SIDEREAL_(PORT|BIND_ADDRESS|STORAGE_PATH|DATABASE_PATH|DATABASE_TLS_PATH|ALLOWED_ORIGINS|TRUSTED_PROXIES))=' .env.example`
- **THEN** it prints nothing and exits with status 1

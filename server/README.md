# Sidereal server

The Rust workspace keeps database policy in `core`, public contracts in `plugin-abi`,
and astronomy in `packs/astro`. The thin axum server wires these crates and serves
`GET /healthz` and `GET /readyz`. It also serves the built web shell when `http.web_root` names its folder.
See [architecture](../docs/architecture.md) and [ADR-002](../docs/decisions/ADR-002-core-domain-pack-split.md).

## Prepare development and tests

Install rustup with the stable toolchain, a C linker, Node.js, OpenSSL, and Docker Engine
or Docker Desktop with Compose v2 or newer. [mise](../CONTRIBUTING.md#with-mise) installs
Rust and Node; the C linker, OpenSSL and Docker come from your system.

From the repository root:

```sh
mise run db-up
export TEST_DATABASE_URL=$(mise run db-test-url)
mise run server
```

`mise run server` runs the server with `--config .workspace/dev/sidereal.toml`.
When that file is missing, it first writes it, with `database.url` set to the
fixture's runtime URL, the one `mise run db-url` prints. It never rewrites the
file, so you can edit it; delete it to get a new one. It notes, without either
URL, when the file names another database than the fixture. The server reads
no setting from the environment there: the task removes the override variables
and the old setting names.

Without mise, run the command behind each task instead, as
[`CONTRIBUTING.md`](../CONTRIBUTING.md#without-mise) lists them.

The fixture binds only to loopback. Its Compose project, named volume, and default
port derive from the checkout path. Set `SIDEREAL_DB_PORT` before every task when
another process occupies that port. Database credentials are fixed test-only fixtures. TLS credentials are generated
per checkout under gitignored `.workspace/db-fixture-tls/`; no private key enters Git. Runtime and demo roles cannot create databases; the test role can.
The image's exact patch and digest live only in `server/postgres-image.env`.

Check liveness and database readiness:

```sh
curl localhost:5000/healthz  # 200 {"status":"ok"}
curl localhost:5000/readyz   # 200 {"status":"ready"}, or 503 {"status":"not_ready"}
```

`mise run dev` runs the server and web shell together, with the server started as `mise run server` starts it.
Press Ctrl+C to stop both. If either one exits, the other stops too, and `mise run dev` exits with the first one's status.
Prepare the fixture before running it.

## Verify changes and manage fixture data

```sh
mise run check         # The full gate: Compose configuration, OpenSpec, server, and web
mise run check-server  # The server checks only
mise run db-schema     # Regenerate committed normalized schema descriptions
mise run db-down       # Stop this fixture while retaining its volume
mise run db-test-clean # Remove this fixture's killed-test leftovers only
mise run db-clean      # Explicitly delete this fixture's volume and all its data
```

Database tests use unique temporary databases with a separate supervisor for cleanup
on success and assertion failure. Missing or unreachable `TEST_DATABASE_URL` fails
the gate; tests never fall back to the runtime database or a `sidereal.toml`.

A Rust-only contributor can run cargo directly after preparing the same fixture.
Build the preview helper, `sidereal-preview-worker`, before the server runs:
the server starts it from its own folder to make each image's preview, and an
upload's preview run fails without it. `mise run server` builds both.

The server reads `.workspace/dev/sidereal.toml`, which `mise run server` writes
on its first run. Without that task, write the file yourself first, with the
fixture's runtime database from `mise run db-url`.

```sh
export TEST_DATABASE_URL=$(mise run db-test-url)
mkdir -p .workspace/dev
test -e .workspace/dev/sidereal.toml ||
  printf '[database]\nurl = "%s"\n' "$(mise run db-url)" >.workspace/dev/sidereal.toml
cd server
cargo build -p sidereal-server --bin sidereal-server --bin sidereal-preview-worker
cargo run -p sidereal-server -- --config ../.workspace/dev/sidereal.toml
cargo test
```

An existing PostgreSQL 18 service can replace Docker for database tests. Its test
role needs `CREATEDB`, and the default empty template must match PostgreSQL's standard
template. The TLS tests also expect the service on the URL's port to present the generated
`.workspace/db-fixture-tls/server.crt` and key (run `mise run db-tls` first): `localhost` must verify against the generated `ca.crt`, while
`127.0.0.1` must fail hostname verification. Configure those files with PostgreSQL's
`ssl`, `ssl_cert_file`, and `ssl_key_file` settings. Container-free setup requires these
same test capabilities; prerequisites are never silently skipped. The demo and schema
recipe require the pinned container fixture.

## Configure an instance

Use a dedicated, empty PostgreSQL 18 database. Sidereal does not adopt unrelated
objects, import v0 databases, reset state, or downgrade migrations. Keep other
applications and manual schema additions out of this database.

`sidereal-server` and `siderealctl` read their settings from `sidereal.toml`:
`/etc/sidereal/sidereal.toml`, or the file that `--config <path>` names.
`sidereal.example.toml` at the repository root names every setting. The
[installation guide](../docs/install.md#settings-in-siderealtoml) lists each one with
its type, default and override variable, and explains `${NAME}` and `${file:/path}`
references. The database and HTTP settings are:

| Setting | Default | Purpose |
|---|---|---|
| `database.url` | Required | Dedicated PostgreSQL connection URL |
| `database.startup_timeout_seconds` | `30` | Positive connection and startup-lock deadlines |
| `database.migration_timeout_seconds` | `30` | Positive migration, statement, and database-lock deadlines |
| `http.port` | `5000` | HTTP listen port |
| `http.web_root` | Unset: the server serves no files | Folder of built web shell files to serve. It must hold `index.html` |

The fixture recipes and tests read two environment variables:

| Variable | Default | Purpose |
|---|---|---|
| `TEST_DATABASE_URL` | Required for tests | Separate test role with `CREATEDB`; never a production URL |
| `SIDEREAL_DB_PORT` | Derived from checkout | Loopback port for fixture recipes |

Without explicit `sslmode`, literal loopback, `localhost`, and Unix sockets use
unencrypted local transport. Other hosts require `verify-full`. Explicit modes are
`disable`, `verify-ca`, and `verify-full`. `disable` is an operator's opt-in, including
for a trusted Compose network. `allow`, `prefer`, and `require` are rejected.
Provide `sslrootcert` when verified TLS needs a private CA. Certificate failures
never fall back to plaintext.

With `http.web_root` set, the server answers `GET` and `HEAD` requests with the matching
file, and `/` with `index.html`. An unknown path or a folder path returns 404. Startup
checks the folder before it connects to the database, and fails when the folder is
missing or holds no `index.html`. The server trusts the folder's contents and follows
symbolic links, so only trusted users should be able to write to it. `mise run dev` leaves
`http.web_root` unset, because Vite serves the web shell in development.

The app image is built from the root `Dockerfile` with `docker build .` at the repository
root. It holds the server, the built web shell, and `sidereal.example.toml` as its
`/etc/sidereal/sidereal.toml`, which sets `http.web_root`. The image sets no setting in
its environment. The [installation guide](../docs/install.md) runs it with Docker Compose.

Startup validates version, ownership, migration history, logical schema, and privileges
before writes. It applies forward migrations before binding HTTP. Compatibility
checks ignore owners and grants when comparing structure; required privileges are
checked separately. The configured role needs database `CONNECT`, schema `USAGE`,
read access to both tables, and schema `CREATE` plus migration-table `INSERT` and
`UPDATE` when a migration is pending. Later DDL may require ownership of objects it alters.

Migration SQL and essential records commit together. sqlx's `execution_time` is best
effort and can retain its sentinel after interruption; startup accepts and preserves
it. Failed startup keeps HTTP unbound and reports a safe category and operator action.

Readiness uses separate capacity and a read-only consistent snapshot, with one active
check and a two-second deadline. Concurrent probes can receive 503 immediately.
Database outages leave liveness healthy. A compatible service that answers within
the probe deadline becomes ready within five seconds of accepting connections again.
Use `/healthz` for process restart decisions; readiness failure alone should not restart
the server. Both pools close during graceful shutdown.

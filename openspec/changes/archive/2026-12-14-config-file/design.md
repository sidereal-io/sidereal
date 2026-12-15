<!-- Plain language: Help the next implementer find the approach, understand the choices and act on the plan. Explain necessary technical terms. Put each risk beside its mitigation and each open question beside the decision it affects. -->

## Context

Today every setting is read from the environment, one reader per setting, in `server/crates/server/src/config.rs`: `DatabaseConfig::from_env`, `web_root_from_env`, `storage_root_from_env`, `allowed_origins_from_env` and `trusted_proxies_from_env`. `main.rs` reads `PORT` itself. Each reader already has a pure partner that takes the raw value (`DatabaseConfig::parse`, `web_root`, `storage_root`, `allowed_origins`, `trusted_proxies`). Those partners hold the checks that stay: the URL and TLS rules, the folder checks, the origin and proxy item rules. Their error text names the old variable.

`siderealctl` gets its database settings through a closure, `DatabaseConfig::from_env`, which `siderealctl::run` calls only after the command line is accepted. Its hand-written parser in `siderealctl/args.rs` knows one command and three flags.

The integration tests in `server/crates/server/tests/` start the server and `siderealctl` binaries with `Command::env` and `env_remove`. The scripts (`scripts/dev.sh`, `e2e.sh`, `dev-proxy-check.sh`, `e2e-runner-check.sh`, `instance-verify.sh`, `external-db-verify.sh`, `compose-config-check.sh`) do the same with shell variables. The image sets `PORT` and `WEB_ROOT` in its `ENV`, and Compose sets `DATABASE_URL`, `STORAGE_ROOT` and passes the two proxy settings through.

Constraints that shape the approach:

- The change stays in the `server` crate. `core`, `plugin-abi` and the packs do not change, apart from error text in `core` that names an old variable.
- An error must never show a setting's value. The database URL holds a password, and the proxy and origin lists may hold private addresses.
- The brainstorm decided the file location and flag (D1, D11), a missing file stops start-up (D2), the reference syntax (D3), old names are ignored (D4), the key names (D5), environment overrides exist (D6), lists are arrays (D7), unknown keys stop start-up (D8), how Compose passes the password (D9) and how Compose mounts the file (D12).

## Goals / Non-Goals

**Goals:**

- One loader turns the config file and the environment into one checked set of settings, before the server touches the database or a folder.
- Every start-up error names the file, the key or the variable, and never a value.
- The server, `siderealctl`, the tests and the scripts all reach settings the same way.

**Non-Goals:**

- New settings, layered or included files, reloading the file while the server runs.
- A general configuration framework. The loader knows exactly eight keys.
- Changing what any setting means or how its value is checked, apart from lists becoming arrays.

## Test Seams

- **Primary test seam:** a pure loader function in `config.rs`, `Settings::load(text, env, read_file)`. It takes the file's text, a lookup for environment variables and a reader for referenced files, and returns the checked settings or a `ConfigError`. Unit tests drive every rule here without a process: unknown keys, wrong types, ranges, references, escapes, overrides, precedence, and that no error text holds a value. The pure loader covers parsing, override selection, reference expansion and scalar and list checks only. The checks that touch the filesystem or the database client (resolving the web root, the storage overlap, the config-file-inside-web-root check, parsing `database.url` and reading certificate files) stay in a start-up stage after it, tested through the binaries, and still finish before the first database connection.
- **Dev-script seam:** `scripts/dev-supervisor-check.sh` copies `scripts/dev.sh` into a scratch app folder, and `dev.sh` finds its root from its own location, so `.workspace/dev/sidereal.toml` is written inside that folder, never in the contributor's checkout. Its stub phases prove the file it writes or keeps, the arguments and the environment the server gets. A real-server phase puts a `cargo` shim on `PATH` that runs the built `sidereal-server` binary with the arguments after `--`, against the PostgreSQL fixture, and asserts the `dev-commands` scenarios' server outcomes: `/readyz` answers 200 on port 5000, an edited file's `http.port = 5905` is the port that listens, exported decoys do not reach the server, and an edited `"${DATABASE_URL}"` stops with a missing-variable error.
- **File-opening seam:** the production reader that the loader is given, `read_regular_file(path, limit)` in `config.rs`. An injected reader cannot prove that a real open does not block, so unit tests call the production reader on real files: a named pipe with no writer (made with `mkfifo` in a temporary folder), a folder, a file of exactly 64 KiB and one of 65537 bytes. Each pipe test runs under a timeout, so a blocking open fails the test instead of hanging it.
- **Default-path seam:** the argument parser returns the config path, `/etc/sidereal/sidereal.toml` when no `--config` is given, and unit tests prove that choice and that `SIDEREAL_CONFIG` does not change it. Host integration tests never start a binary without `--config` while a file exists at `/etc/sidereal/sidereal.toml`: the tests for the default-path scenarios (no file there, `SIDEREAL_CONFIG` ignored, `--help` needs no file) first check that the path is absent, and fail with a message naming it, without starting the binary, when it exists. The image's own default file is proved by `mise run instance-verify`, inside the container.
- **Existing seams reused:** the integration tests that start the binaries (`tests/database.rs`, `storage.rs`, `access.rs`, `journey.rs`, `readiness/`, `siderealctl.rs`, `web_root.rs`) prove the flag, the default path, the missing-file error and that old variables are ignored. They move to one helper in `tests/common` that writes a `sidereal.toml` to a temporary folder and passes `--config`. `scripts/compose-config-check.sh` and `mise run instance-verify` prove the Compose wiring.

## Scrutiny Tier & Blast Radius

- **Tier:** high
- **Blast radius:** how every process gets its settings: the `server` crate's start-up path and `siderealctl`, the image, every Compose file, `.env.example`, the dev and CI scripts, and the install guide. It moves secrets (the database password) and a trust setting (`http.trusted_proxies`) to a new source, and adds a second source, environment overrides. No database schema, API route, `plugin-abi` or pack changes.

## Decisions

### 1. Parse the file with the `toml` crate into `serde` structs that deny unknown fields

Add `toml` and `serde` (with `derive`) to the `server` crate. A `RawFile` struct has three optional sections, `http`, `database` and `storage`, each a struct with `#[serde(deny_unknown_fields)]`, and the file struct denies unknown sections too. Every key is optional at this stage, so an override can supply a key the file leaves out.

The raw string values are kept as written, and the three numbers are read as TOML integers (`i64`) with no range applied yet. Parsing the file comes first, so a wrong type in the file (`port = "5000"`) stops start-up even when an override sets that key. Range checks run later, only on the value the server will use (D17): `http.port` from 0 to 65535 and each timeout at least 1. A valid override therefore hides an out-of-range file value such as `startup_timeout_seconds = 0`, and an out-of-range override stops start-up naming the variable. References are resolved after overrides are applied (decision 4), then each value goes through the existing checks (decision 6).

Alternatives: a hand-written TOML reader (more code to get wrong for no gain); `figment` or `config-rs`, which merge files and environment for us (they bring their own environment naming and precedence, and their error text quotes values).

### 2. Never pass the `toml` crate's error text to the user

The `toml` crate's parse error quotes the line it failed on, and that line may hold the database password. The loader maps every parse error to its own `ConfigError` text: the file path, the line and column, and the key when there is one. A type error (`port = "5000"`) becomes `sidereal.toml: http.port must be a whole number`. An unknown key becomes `sidereal.toml: unknown key http.trusted_proxy`.

A unit test feeds a broken line that holds a distinctive secret and asserts that no `ConfigError` text holds it.

### 3. Find the file at `/etc/sidereal/sidereal.toml` or `--config <path>`

`sidereal-server` gains a small argument parser: `--config <path>` and `--help`. Anything else, or `--config` with no value, prints usage to stderr and exits with status 2, before any setting is read. `siderealctl` accepts `--config <path>` before or after its command, and lists it in its usage text. `siderealctl --help` still needs no file.

A missing or unreadable file stops start-up with `config file not found: <path>` or `cannot read config file: <path>`, for the default path and a given path alike (D2). The config file must also be a regular file once symbolic links are followed. Both binaries open it through the same `read_regular_file` as a `${file:...}` reference (decision 5), with no size limit, so a folder, a named pipe or a device given as `--config` stops start-up at once with `config file is not a regular file: <path>`, before the database deadlines start. The preview worker does not change (D11).

### 4. Environment overrides: `SIDEREAL_<SECTION>_<KEY>`, and the environment wins

Each of the eight settings has exactly one override variable, the section and key in upper case:

| Setting | Override variable |
|---|---|
| `http.port` | `SIDEREAL_HTTP_PORT` |
| `http.web_root` | `SIDEREAL_HTTP_WEB_ROOT` |
| `http.allowed_origins` | `SIDEREAL_HTTP_ALLOWED_ORIGINS` |
| `http.trusted_proxies` | `SIDEREAL_HTTP_TRUSTED_PROXIES` |
| `database.url` | `SIDEREAL_DATABASE_URL` |
| `database.startup_timeout_seconds` | `SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS` |
| `database.migration_timeout_seconds` | `SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS` |
| `storage.root` | `SIDEREAL_STORAGE_ROOT` |

Rules:

- **Precedence.** A set override variable replaces the file's value for that key, whatever the file holds, including a reference. The file's reference for that key is then not read, so a missing variable or file behind it does not stop start-up. This is how Backstage's `APP_CONFIG_*` behaves, and it lets a systemd unit or a test change one key without editing the file.
- **Set means present.** A variable that is present but empty counts as set, and means the same as an empty value in the file.
- **Values are literal.** An override's value is never searched for references. `SIDEREAL_DATABASE_URL='postgres://u:${X}@h/db'` means those exact characters.
- **Lists.** An override for `http.allowed_origins` or `http.trusted_proxies` is a comma-separated list, spaces around items ignored, as today. An empty value is an empty list.
- **Numbers.** An override for a number holds decimal digits only.
- **Exact names only.** The server reads only these eight names. It ignores every other variable, including `SIDEREAL_HOST_*`, the old names (D4) and a misspelt override. Refusing unknown `SIDEREAL_*` names would stop servers whose shells still export host settings, which D4 rules out.
- **Visible.** After loading, and before it connects to the database, the server prints one line to stderr naming each override variable it used, such as `settings from the environment: SIDEREAL_DATABASE_URL`, and never their values. Nothing is printed when none was used. This keeps the file from silently disagreeing with the running server, and it matters most when the connection then fails. Because the line can come first, every database failure scenario in `postgres-foundation` that said the output starts with a phrase, and their tests in `tests/database.rs` and `tests/readiness/`, look for a line of stderr that starts with the failure text, not for output that starts with it (D20). `siderealctl` prints no such line, so the `instance-access` scenarios that say its stderr starts with a phrase stay as they are.
- A missing file still stops start-up, even when overrides cover every key (D2).

`siderealctl` reads the same overrides, because it must reach the same database as the server. It runs the same parse step as the server, so invalid TOML, an unknown section or key and a wrong type stop it with the same errors. It then expands references and runs value checks only for the three `database` settings. A broken `storage.root`, `http.web_root` or proxy list, or an unreadable reference in one of them, therefore cannot block an admin password reset. The loader exposes this as a second entry point, `Settings::load_database(text, env, read_file)`, that shares the parse and override steps.

Alternatives: the file wins over the environment (then an override cannot change a key the file sets, which defeats its purpose); Backstage's exact names, `APP_CONFIG_database_url` (not a name Sidereal uses anywhere, and lower case breaks shell conventions); overrides that accept TOML syntax for lists (harder to write in a unit file than a comma list, and no different for the other six keys).

### 5. References: `${VAR}`, `${file:/path}` and `$${`

The loader expands references in every string value in the file, array items included, after overrides are applied. Numbers are never expanded.

- `${NAME}` is replaced by the environment variable `NAME`. `NAME` matches `[A-Za-z_][A-Za-z0-9_]*`. A variable that is not present stops start-up: `sidereal.toml: database.url references environment variable POSTGRES_PASSWORD, which is not set`. An empty variable gives an empty string.
- `${file:/path}` is replaced by the contents of the file at `/path`, which must be absolute. The loader reads it with `read_regular_file(path, 64 KiB)`, which opens the path, checks with `metadata` on the open handle that it is a regular file (symbolic links followed), and reads at most 64 KiB plus one byte through `Read::take`. A folder, a named pipe or a device is refused before any read, so a pipe with no writer cannot hold up start-up, and a larger file is refused once the extra byte arrives. The existing certificate reader in `config.rs` already checks for a regular file the same way. One trailing line ending (`\n` or `\r\n`) is removed, because secret files usually end with one. A path that is missing, unreadable, not a regular file, not UTF-8, or larger than 64 KiB stops start-up, and the error names the key and the path. On Linux, opening a named pipe for reading blocks until a writer appears, so the loader opens with `O_NONBLOCK` (`OpenOptionsExt::custom_flags`) and checks the type before reading.
- `$${` writes a literal `${`. A `$` not followed by `{` is itself.
- `${` with no closing `}`, an empty name, or a name with other characters stops start-up, naming the key.
- A replacement is never expanded again, so a password that holds `${` is safe.

The expanded value is held only in memory. It never appears in an error or a log line. The database URL's password must still be URL-safe, as `.env.example` already requires for `POSTGRES_PASSWORD`.

Alternative considered and rejected by the user in the brainstorm: table form `{ file = "..." }`, which cannot put a password inside the URL.

### 6. Keep the existing checks, fed from the loaded settings

The pure checkers keep their logic and change their inputs and error text:

- `DatabaseConfig::parse` takes the url and two `u64` timeouts. Errors name `database.url`, `database.startup_timeout_seconds` and `database.migration_timeout_seconds`. `DatabaseError` text in `core` that names `DATABASE_URL` names `database.url` instead.
- `web_root` and `storage_root` take an optional path. An empty `http.web_root` means no web root, as an empty `WEB_ROOT` did. An empty `storage.root` is an error, as an empty `STORAGE_ROOT` was. Errors and the overlap message name `storage.root` and `http.web_root`.
- `allowed_origins` and `trusted_proxies` take a list of strings. Spaces around each item are trimmed, as they are today, and each item is then checked by the existing `listed_origin` and `listed_proxy`. An empty item, such as `""`, is refused like any other malformed item. Errors name `http.allowed_origins` or `http.trusted_proxies` and never the item.
- `http.port` is a whole number from 0 to 65535, default 5000. Port 0 lets the system pick a free port; the tests rely on this.
- The access layer's 400 body becomes `{"error":"untrusted proxy: set http.trusted_proxies"}`.
- When `http.web_root` is set, start-up resolves the config file's path with symbolic links followed and refuses to start when it lies inside the resolved web root, naming the config file's path and `http.web_root`. This sits beside the existing storage overlap check and uses the same resolved web root. Without it, a config file that holds a literal password and sits in the web root could be fetched through the static fallback. The check sees only where the config file's own path resolves. It cannot see a symbolic link or a mount inside the web root that points at the file, and the static file service follows links. As for managed storage today, that is the operator's job (D16): the install guide says that no file in `http.web_root`, link or mount included, may expose `sidereal.toml` or a file that a `${file:...}` reference names. The server cannot know which referenced files hold secrets, so the guide's warning covers those too.

The `*_from_env` functions are removed. `main.rs` calls one `load_settings(args)` and passes its parts on, in the same order as today, so every check still runs before the database is touched.

Defaults when a key is absent from both the file and the environment: `http.port` 5000; `http.web_root` none; both lists empty; both timeouts 30; `storage.root` none. `database.url` has no default. When it is missing, start-up stops with `missing database configuration: set database.url`.

### 7. Compose: the example file is the image's default, and Compose always mounts Sam's copy

- A new tracked `sidereal.example.toml` at the repo root sets `http.web_root = "/usr/share/sidereal/web"`, `database.url = "postgres://sidereal:${POSTGRES_PASSWORD}@db:5432/sidereal?sslmode=disable"` and `storage.root = "/var/lib/sidereal/storage"`, and shows the other five settings (`http.port`, `trusted_proxies`, `allowed_origins` and the two timeouts) and a `${file:...}` reference only in comments, so a reader sees every setting but the bundled install sets only the three it needs.
- `.dockerignore` lets `sidereal.example.toml` through. The `Dockerfile` copies it to `/etc/sidereal/sidereal.toml`, owned by root and readable by all, and drops `ENV PORT` and `ENV WEB_ROOT`. The `HEALTHCHECK` asks `http://localhost:5000/readyz`.
- `.gitignore` ignores `sidereal.toml`.
- `compose.app.yml` mounts `./sidereal.toml` read-only at `/etc/sidereal/sidereal.toml`, with `create_host_path: false`, and sets no setting in `environment`. It drops `STORAGE_ROOT`, `SIDEREAL_TRUSTED_PROXIES` and `SIDEREAL_ALLOWED_ORIGINS`.
- `compose.yml` passes only `POSTGRES_PASSWORD` to the app, with the same `:?` guard the `db` service uses.
- `compose.external-db.yml` passes only `DATABASE_PASSWORD` to the app, as `${DATABASE_PASSWORD:-}`, so external mode still resolves without it (an install that authenticates by certificate needs no password). Sam keeps the external password in `.env`, private as it is today, and sets `database.url` in `sidereal.toml` with `${DATABASE_PASSWORD}` in place of the password. `sidereal.toml` then holds no secret and can stay readable by all, which the container's user 10001 needs. When Sam keeps the example's URL, the server stops naming `POSTGRES_PASSWORD` and `database.url` (D19).
- The host settings are renamed: `SIDEREAL_HOST_PORT`, `SIDEREAL_HOST_BIND_ADDRESS`, `SIDEREAL_HOST_STORAGE_PATH`, `SIDEREAL_HOST_DATABASE_PATH`, `SIDEREAL_HOST_DATABASE_TLS_PATH`.
- `.env.example` keeps `POSTGRES_PASSWORD`, adds `DATABASE_PASSWORD` (empty, for external mode), and keeps the `COMPOSE_*` lines and the host settings. Its proxy and database URL lines move into `sidereal.example.toml`.
- The password still reaches the app through its environment, in both modes, so `docker inspect` and `docker compose config` show it, as they show `DATABASE_URL` today. Moving the URL into the file keeps the password out of a file that every local user can read; it does not hide the password from someone who can run Docker commands, who could read the database anyway.
- `.env` must be private, because it holds the password in both modes. `cp .env.example .env` gives a file that every local user can read under the usual `022` umask, so the install guide runs `chmod 600 .env` before the step that writes the password, and the migration steps copy `.env` with `cp -p` after the same `chmod` (D21).

The container keeps listening on 5000. The install guide says not to set `http.port` in a Compose install, and to change `SIDEREAL_HOST_PORT` instead.

When the app container cannot start, for example because a non-database setting is broken, `docker compose exec` has no container to run in. The install guide's recovery section therefore also gives `docker compose run --rm --no-deps app siderealctl reset-admin-password` (D18). Without `--password-stdin`, `siderealctl` asks for the password without showing it; with that flag it reads a plain line, which a person typing at the terminal would see echoed. The guide shows `--password-stdin` only with `-T` and piped input, for scripts. It starts a one-off container of the app service with the same mounts, environment and network, and leaves the database container as it is. `siderealctl`'s database-only loader (decision 4) lets it run while `storage.root` or the web root is broken.

The server reads `sidereal.toml` once, when it starts. Compose recreates a container only when its configuration changes, and editing a mounted file does not change it, so `docker compose up -d --wait` would leave the old settings running: a proxy Sam removed from `http.trusted_proxies` would stay trusted. The install guide therefore gives `docker compose up -d --force-recreate --wait app` as the restart after every edit to `sidereal.toml`, and keeps `docker compose up -d --wait` for edits to `.env`.

### 8. Scripts and tests write a config file and clear the override variables

- A test helper in `server/crates/server/tests/common/mod.rs` writes a `sidereal.toml` from a list of key–value pairs into a temporary folder, and returns a `Command` with `--config` set and all eight override variables removed. Every test that starts a binary uses it. It also removes the eight old names (`DATABASE_URL`, `WEB_ROOT`, `STORAGE_ROOT`, `PORT`, `DATABASE_STARTUP_TIMEOUT_SECONDS`, `DATABASE_MIGRATION_TIMEOUT_SECONDS`, `SIDEREAL_TRUSTED_PROXIES` and `SIDEREAL_ALLOWED_ORIGINS`), so a file that references one of them cannot pick up a caller's value.
- `scripts/e2e.sh`, `dev-proxy-check.sh` and `e2e-runner-check.sh` write a `sidereal.toml` into their run folder and pass `--config`. They unset the eight override variables and the eight old names before starting the server, so a caller's exports never reach it, even through a `${DATABASE_URL}` reference in a file.
- `scripts/dev.sh server` writes `.workspace/dev/sidereal.toml` when it is missing, with `database.url` set to the fixture's runtime URL that `db-fixture.sh url` prints, and runs the server with `--config` on it. It prints the path, so a contributor can edit the file to use another database. An existing file is never rewritten. When its `database.url` differs from the fixture's URL, for example after `SIDEREAL_DB_PORT` changed, the script prints a note, with neither URL, saying that deleting the file writes a new one. It unsets the eight override variables and the eight old names, so an edited dev file that references `${DATABASE_URL}` stops with a missing-variable error instead of reaching an exported database. `mise run server` describes itself as running the server against that file.
- `mise run dev` runs Vite, whose proxy in `web/vite.config.ts` targets `SIDEREAL_DEV_PROXY_TARGET`, or `http://localhost:5000` when it is unset. `CONTRIBUTING.md` says that port 5000 is the default proxy target, and that a contributor who changes `http.port` in the dev file must set `SIDEREAL_DEV_PROXY_TARGET` to match, such as `http://localhost:5905` (D15). The proxy code does not change.
- `instance-verify.sh` and `external-db-verify.sh` copy `sidereal.example.toml` (or write an external one) into their work folder and use the new host setting names. Both run Compose with `--project-directory` set to the checkout, so `./sidereal.toml` in `compose.app.yml` would resolve to the checkout's own file. Each therefore writes an override file in its work folder that replaces the `/etc/sidereal/sidereal.toml` mount with its own copy, passes it with `-f` after the other Compose files, and, before starting any container, reads `docker compose config --format json` and fails unless that mount's source is its own copy. Their `$STORAGE_ROOT` and `$WEB_ROOT` uses inside the container become the fixed paths.
- `instance-verify.sh` also checks, against the image it built and the running instance, what a daemon-free check cannot see: the image's `/etc/sidereal/sidereal.toml` equals `sidereal.example.toml` and is readable but not writable by user 10001; the image's environment holds no setting; the health check asks port 5000; with `trusted_proxies = ["127.0.0.1"]` set explicitly in its scratch `sidereal.toml`, a forwarded request to `127.0.0.1` answers 200, and after the entry is removed and `docker compose up -d --force-recreate --wait app` runs, the same request answers 400, so the check proves the change and not only the end state; a project directory with no `sidereal.toml` fails `docker compose up -d` without creating an app container or the file; and, with the app stopped, `docker compose run --rm --no-deps -T app siderealctl reset-admin-password --username <name> --password-stdin`, fed from a pipe, exits 0.
- `external-db-verify.sh` writes its `sidereal.toml` with mode 644 and `${DATABASE_PASSWORD}` in `database.url`, keeps the generated password only in its private `.env`, and checks both before start. It also runs the three `external-postgres` failure scenarios (an unchanged example file, no `database.url`, a rejected password), each in its own project, waiting a bounded time for the app to exit or restart and checking the captured logs.
- `compose-config-check.sh` checks the mount, that `POSTGRES_PASSWORD` is the only app variable in bundled mode, that `DATABASE_PASSWORD` is the only one in external mode, and the renamed host settings.
- `e2e-runner-check.sh` today proves which database the server used by reading `DATABASE_URL` from `/proc/<pid>/environ`. Reading the run folder's `sidereal.toml` would not prove which database the server used. Instead the check creates an empty decoy database through the fixture's test role, exports `DATABASE_URL` and `SIDEREAL_DATABASE_URL` naming it, runs the server, and then asserts that the decoy still holds no table, `_sqlx_migrations` included. It drops the decoy when it ends. It is a Bash script, so tasks run it with `bash`.
- The CI `e2e` job check looks for neither `DATABASE_URL` nor `SIDEREAL_DATABASE_URL` in the job's environment blocks or run commands.

### 9. Record the configuration model in an ADR

Settings in a TOML file, with references and environment overrides, is costly to reverse once a release ships: every install's file and unit would change. The ADR step records it.

## Risks / Trade-offs

- [The file is no longer the whole truth: an override variable silently beats the file] → The server prints the names of the override variables it used at start. The install guide lists the eight names and says the environment wins.
- [A misspelt override, such as `SIDEREAL_HTTP_TRUSTED_PROXY`, is ignored without a word] → The start-up line shows which overrides were used, so a missing one is visible. Refusing unknown names was rejected because it would stop servers whose shells export host settings.
- [Sam's copied `sidereal.toml` is not readable by the container's user 10001, for example after `chmod 600`] → The server's missing-or-unreadable error names the path. The install guide says to keep the file readable by user 10001, and to put secrets in `.env` or a referenced file instead of making the whole file private.
- [A setting's value leaks through a parse error or a log line] → Decision 2 maps every error; unit tests assert that error text never holds a distinctive secret, for parse errors, type errors, bad references and bad list items.
- [Sam sets `http.port` in a Compose install and the health check and port mapping break] → The example file leaves `http.port` out, and the install guide says to change `SIDEREAL_HOST_PORT` instead.
- [Skipping the copy step makes `docker compose up` fail with a bind-mount error that does not mention Sidereal] → The install guide puts the copy step beside the `.env` step, and `docs/install.md` names the error message Compose prints.
- [`sidereal.toml` must be readable by user 10001, so a copy made under the usual `022` umask is readable by every local user, and a password written into it would leak] → Neither mode puts a password in the file. Bundled mode references `${POSTGRES_PASSWORD}`, and external mode references `${DATABASE_PASSWORD}`; both stay in the private `.env` (D9, D19). The install guide says never to write a password into `sidereal.toml`. `external-db-verify.sh` writes its `sidereal.toml` with mode 644 and checks that it holds no credential, while its `.env` stays private under its `umask 077`.
- [`.env` holds the password in both modes, and `cp .env.example .env` under the usual `022` umask makes it readable by every local user; a backup made with plain `cp` from a readable `.env` is readable too] → The install guide runs `chmod 600 .env` before the password step, and the migration steps run `chmod 600 .env` and copy with `cp -p` (D21). `external-db-verify.sh` already writes its `.env` under `umask 077`.
- [A rejected external password is reported as `database login rejected`, whose text does not name `database.url`] → The verification asserts that phrase for the rejected password, after its own successful start has shown that the same fixture and URL authenticate (D22). The login-rejected message keeps its text: it names the credentials, which may come from `database.url` or a referenced variable.
- [Contributors' shells and `.env` files hold old names] → The server ignores them (D4). `CONTRIBUTING.md` lists the renames once.
- [A config file or a referenced secret file sits inside `http.web_root` and is served to anyone] → The server refuses to start when the config file lies inside the web root (decision 6). The install guide warns against keeping referenced secret files there, and says that no link or mount may expose either kind of file inside the web root, which the server cannot see (D16).
- [An install took a host setting, such as `SIDEREAL_BIND_ADDRESS=127.0.0.1`, from a shell export or a launch script instead of `.env`, so moving `.env` alone loses it and the instance publishes on `0.0.0.0`] → The migration steps list the old names to look for in exports and launch scripts as well as `.env`, and check the published address and port with `docker compose config` before the first start (Migration & Rollback).
- [Sam edits `sidereal.toml` and restarts with a command that does not recreate the container] → The guide gives `docker compose up -d --force-recreate --wait app` for every `sidereal.toml` edit (decision 7).

## Migration & Rollback

No database migration. Each contributor and test instance moves once:

1. When the instance has a `.env`, make it private and keep a private copy of it: `chmod 600 .env && cp -p .env .env.bak` (git ignores `*.bak`, so the copy, which holds the password, is never committed; `-p` keeps the copy's mode at 600) (D21). For a server run without Compose, also keep private copies, mode 600, of the launch script or unit file of each binary and of any environment file it loads, so rollback can restore them.
2. Find every old name the instance actually used, not only those in `.env`. The current guide lets the shell override `.env`, so also look in the shell's exports and any launch script or unit file that runs `docker compose`. List names only, so no password is printed: `env | cut -d= -f1 | grep -E '^(SIDEREAL_.*|DATABASE_URL|DATABASE_STARTUP_TIMEOUT_SECONDS|DATABASE_MIGRATION_TIMEOUT_SECONDS|STORAGE_ROOT|WEB_ROOT|PORT)$'`, and search launch scripts for the same names. If the search finds any of the eight override names (`SIDEREAL_HTTP_PORT`, `SIDEREAL_HTTP_WEB_ROOT`, `SIDEREAL_HTTP_ALLOWED_ORIGINS`, `SIDEREAL_HTTP_TRUSTED_PROXIES`, `SIDEREAL_DATABASE_URL`, `SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS`, `SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS`, `SIDEREAL_STORAGE_ROOT`), which no earlier version read, decide for each one before the first start: keep it only if it holds the value you mean, because it will win over the file for both binaries; otherwise remove it from every export, environment file and launch script that sets it.
3. In a Compose install, copy `sidereal.example.toml` to `sidereal.toml`; for a server run without Compose, write the file where its launch script will name it. Move each old server setting into it, from wherever step 2 found it: `PORT` to `http.port`, `WEB_ROOT` to `http.web_root`, `SIDEREAL_ALLOWED_ORIGINS` to `http.allowed_origins` and `SIDEREAL_TRUSTED_PROXIES` to `http.trusted_proxies` (both as TOML arrays), `DATABASE_URL` to `database.url`, the two `DATABASE_*_TIMEOUT_SECONDS` names to `database.startup_timeout_seconds` and `database.migration_timeout_seconds`, and `STORAGE_ROOT` to `storage.root`. In a Compose install, leave `http.port`, `http.web_root` and `storage.root` as the example sets them. A server run without Compose reads `/etc/sidereal/sidereal.toml`, or the file that `--config <path>` names, so its launch script gains that flag. Neither binary reads `.env`, which only Compose loads, so a server run without Compose gets its password another way: a `${file:/path}` reference to a file readable only by the server's user, or `${DATABASE_PASSWORD}` set by its process manager, such as a systemd `EnvironmentFile=` with mode 600. `siderealctl` needs the same source when it runs. For an external URL in a Compose install, put `${DATABASE_PASSWORD}` in place of its password, and move the password, still percent-encoded, into `.env` as `DATABASE_PASSWORD`. For a server run without Compose, use the password source named above. Never write a password into `sidereal.toml`, which stays readable by all.
4. Rename the host settings to their `SIDEREAL_HOST_*` names, in `.env` and in every export or launch script step 2 found.
5. Before the first start, run `docker compose config` and check that the `app` service's published port has the `host_ip` and `published` values the old instance used. Its output shows the bundled `POSTGRES_PASSWORD` and an external `DATABASE_PASSWORD`, so do not paste or share it.
6. Rebuild the image and run `docker compose up -d --force-recreate --wait`.

Rollback is a revert of the pull request, then, in a Compose install, restoring the old `.env` from the copy (`cp .env.bak .env`), undoing any renamed exports, and rebuilding. For a server run without Compose, rollback restores the copies step 1 kept, which brings back the old environment variables and drops `--config` from both binaries' invocations (the old `siderealctl` rejects that flag), rebuilds and restarts the old server, and checks that `/readyz` answers 200. The restore matters: the old Compose files read `SIDEREAL_BIND_ADDRESS`, and with only the renamed `SIDEREAL_HOST_BIND_ADDRESS` in `.env` they fall back to binding `0.0.0.0`. The change adds no data, so nothing else needs undoing. `CONTRIBUTING.md` lists these steps with the renames.

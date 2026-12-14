<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## ADDED Requirements

### Requirement: The development server runs from its own config file

`mise run server`, and `sh scripts/dev.sh server` that it runs, SHALL run the server with `--config .workspace/dev/sidereal.toml`, printing that path first. When the file is missing, the task SHALL first write it, with `database.url` set to the URL that `sh server/scripts/db-fixture.sh url` prints. When it exists, the task SHALL leave it unchanged. When its `database.url` differs from the fixture's, the task SHALL print a note, with neither URL, that deleting the file writes a new one.

#### Scenario: A fresh checkout gets a config file

- **GIVEN** a prepared PostgreSQL fixture and no `.workspace/dev/sidereal.toml`
- **WHEN** a contributor runs `mise run server` at the repo root
- **THEN** `.workspace/dev/sidereal.toml` exists, and its `database.url` equals the output of `sh server/scripts/db-fixture.sh url`
- **AND** the task's output names the path `.workspace/dev/sidereal.toml`
- **AND** `curl -s http://localhost:5000/readyz` answers with status 200 once the server has built

#### Scenario: A contributor's edited config file is kept

- **GIVEN** a `.workspace/dev/sidereal.toml` that a contributor edited to set `http.port = 5905`
- **WHEN** the contributor runs `mise run server`
- **THEN** the file's contents are the same as before the run
- **AND** the server listens on port 5905

#### Scenario: A config file for an old fixture port gets a note

- **GIVEN** a `.workspace/dev/sidereal.toml` whose `database.url` differs from the output of `sh server/scripts/db-fixture.sh url`
- **WHEN** the contributor runs `mise run server`
- **THEN** the file's contents are the same as before the run
- **AND** the task's output says the file names another database and that deleting `.workspace/dev/sidereal.toml` writes a new one
- **AND** the task's output holds neither the file's `database.url` nor the fixture's URL

### Requirement: The contributor guide says how the dev proxy follows http.port

`mise run dev` runs the web shell's dev server, which forwards API requests to `SIDEREAL_DEV_PROXY_TARGET`, or to `http://localhost:5000` when that is unset. `CONTRIBUTING.md` SHALL say that port 5000 is the default proxy target, and that a contributor who changes `http.port` in `.workspace/dev/sidereal.toml` must set `SIDEREAL_DEV_PROXY_TARGET` to match.

#### Scenario: The contributor guide says how the proxy follows http.port

- **WHEN** a reviewer reads the development section of `CONTRIBUTING.md`
- **THEN** it says that port 5000 is the default proxy target of `mise run dev`
- **AND** it says that a changed `http.port` in `.workspace/dev/sidereal.toml` needs `SIDEREAL_DEV_PROXY_TARGET` set to match, such as `http://localhost:5905`

### Requirement: The development server ignores exported settings

Before it starts the server, `mise run server` SHALL remove the eight override variables from the server's environment: `SIDEREAL_HTTP_PORT`, `SIDEREAL_HTTP_WEB_ROOT`, `SIDEREAL_HTTP_ALLOWED_ORIGINS`, `SIDEREAL_HTTP_TRUSTED_PROXIES`, `SIDEREAL_DATABASE_URL`, `SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS`, `SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS` and `SIDEREAL_STORAGE_ROOT`. A setting the shell exports under an override name never reaches the development server.

#### Scenario: Exported settings do not reach the development server

- **GIVEN** a prepared PostgreSQL fixture and the `.workspace/dev/sidereal.toml` that `mise run server` wrote
- **WHEN** a contributor runs `mise run server` in a shell that exports `DATABASE_URL` and `SIDEREAL_DATABASE_URL`, both set to `postgresql://nobody:wrong@127.0.0.1:1/none`, and `SIDEREAL_HTTP_PORT=5906`
- **THEN** `curl -s http://localhost:5000/readyz` answers with status 200 once the server has built, because the server uses the fixture's runtime database from the config file
- **AND** nothing listens on port 5906

### Requirement: The development server ignores old setting names

`mise run server` SHALL also remove the eight old names from the server's environment: `DATABASE_URL`, `WEB_ROOT`, `STORAGE_ROOT`, `PORT`, `DATABASE_STARTUP_TIMEOUT_SECONDS`, `DATABASE_MIGRATION_TIMEOUT_SECONDS`, `SIDEREAL_TRUSTED_PROXIES` and `SIDEREAL_ALLOWED_ORIGINS`, so an edited dev file that references one cannot reach the caller's value.

#### Scenario: An edited dev file cannot reach an exported old name

- **GIVEN** a `.workspace/dev/sidereal.toml` whose `database.url` is `"${DATABASE_URL}"`
- **WHEN** a contributor runs `mise run server` in a shell that exports `DATABASE_URL` naming another database
- **THEN** the server exits with a non-zero status, and stderr names `DATABASE_URL` as a missing variable
- **AND** the other database is never connected to

### Requirement: The instance check mounts its own config file

Compose resolves `./sidereal.toml` against the checkout, so `mise run instance-verify` SHALL mount its own copy of `sidereal.example.toml` at `/etc/sidereal/sidereal.toml` through an override file in its work folder. Before it starts any container, it SHALL exit with a non-zero status unless the resolved mount at that target has its own copy as its source.

#### Scenario: The instance mounts the check's own config file

- **GIVEN** a `sidereal.toml` at the repo root that differs from `sidereal.example.toml`
- **WHEN** a contributor runs `mise run instance-verify`
- **THEN** before any container starts, the check confirms that the `app` volume whose target is `/etc/sidereal/sidereal.toml` has its work folder's copy as its source
- **AND** `docker inspect` of the disposable `app` container shows that mount source, not the repo root's `sidereal.toml`

## MODIFIED Requirements

### Requirement: One command runs the server and the web shell

`mise run dev` SHALL start the server and the web shell together against the prepared fixture database, through `.workspace/dev/sidereal.toml`. It SHALL start the server as `mise run server` does. One interrupt, such as Ctrl-C, SHALL stop both. When either one exits, `mise run dev` SHALL stop the other and exit. It SHALL exit with a non-zero status when either one failed. `mise run dev` SHALL NOT clear the terminal, so earlier output, such as a cargo error, stays visible.

#### Scenario: A fresh clone runs the stack

- **WHEN** a contributor clones the repo and prepares PostgreSQL with `mise run db-up`
- **AND** runs `mise run dev` at the repo root, with no other setup
- **AND** opens `http://localhost:5173` once the server has built
- **THEN** the page shows `healthy`
- **AND** the repo root still has no `node_modules` folder

#### Scenario: Ctrl-C stops the whole stack

- **GIVEN** a prepared compatible database and the `.workspace/dev/sidereal.toml` that `mise run server` writes
- **WHEN** `mise run dev` is running and the contributor presses Ctrl-C
- **THEN** `mise run dev` exits with status 130
- **AND** within 5 seconds nothing listens on port 5000 or port 5173
- **AND** nothing that `mise run dev` started is still running, including a process whose parent exited before the interrupt

#### Scenario: The terminal keeps earlier output

- **GIVEN** a prepared compatible database and the `.workspace/dev/sidereal.toml` that `mise run server` writes
- **WHEN** a tester runs `script -qc 'mise run dev' dev.log` at the repo root on Linux
- **AND** stops it with Ctrl-C after the web shell's dev server listens on port 5173
- **THEN** `dev.log` contains none of these escape sequences: `ESC [ 2 J`, `ESC [ 0 J`, `ESC [ J`, or `ESC c`

#### Scenario: The web shell fails to start

- **GIVEN** a prepared compatible database and the `.workspace/dev/sidereal.toml` that `mise run server` writes
- **WHEN** another process listens on port 5173, and a contributor runs `mise run dev`
- **THEN** `mise run dev` exits with a non-zero status within 10 seconds
- **AND** nothing that `mise run dev` started is still running

#### Scenario: The web shell fails just before the server stops

- **WHEN** the web shell exits with status 23, and the server exits with status 0 less than a second later
- **THEN** `mise run dev` exits with status 23

#### Scenario: The web shell fails just after the server stops

- **WHEN** the server exits with status 0, and the web shell exits with status 23 less than a second later
- **THEN** `mise run dev` exits with status 23

#### Scenario: A service exits and leaves a child running

- **WHEN** the web shell starts a child process and then exits with status 23, while the server keeps running
- **THEN** `mise run dev` exits with status 23
- **AND** the web shell's child process is no longer running

### Requirement: Root tasks report fixture connection settings

`mise run db-url` SHALL report the runtime fixture URL for the selected worktree project and loopback port, and `mise run db-test-url` its separate test-role URL. Both SHALL use only fixture credentials, and SHALL NOT read or print a production database URL from `DATABASE_URL`, `SIDEREAL_DATABASE_URL` or a `sidereal.toml`. The guidance SHALL show exporting the test URL as `TEST_DATABASE_URL` for the server tests, and say that `mise run server` writes the runtime URL into its own config file.

#### Scenario: Fixture URLs match the selected port
- **WHEN** a contributor selects a fixture port and runs `mise run db-url` and `mise run db-test-url`
- **THEN** both URLs use that port, their distinct documented roles, and explicit `sslmode=disable`

#### Scenario: Production configuration stays private
- **WHEN** a contributor runs either URL task with the same distinctive production database URL in `DATABASE_URL` and `SIDEREAL_DATABASE_URL`, and as `database.url` in a `sidereal.toml` at the repo root
- **THEN** the output contains only the fixture URL and no part of that production connection string

### Requirement: The instance check covers the password, storage, retention and logs

`mise run instance-verify` SHALL also run these checks, and SHALL exit with a non-zero status when any one fails:

- Compose refuses to start without `POSTGRES_PASSWORD`;
- the app user can write to the storage volume;
- the `db` container keeps its data in the project's named database volume;
- the migration records are identical after `docker compose down` and a new start;
- the container logs do not contain a generated password, after a successful start and after a failed database login.

#### Scenario: The app logs its connection URL

- **WHEN** a tester changes the app so that it writes its `database.url` value to the log when it starts, then runs `mise run instance-verify`
- **THEN** the command exits with a non-zero status

### Requirement: The instance check keeps to its own project and settings

`mise run instance-verify` SHALL use its own Compose project name, its own image tag, its own generated password, its own host port and its own copy of `sidereal.example.toml`.
It SHALL NOT read or change the `.env` file or the `sidereal.toml` file at the repo root. `POSTGRES_PASSWORD` and `SIDEREAL_HOST_PORT` values in the caller's shell SHALL NOT reach the disposable instance.

#### Scenario: The caller's shell holds conflicting settings

- **GIVEN** a shell that exports `POSTGRES_PASSWORD=shellsecret` and `SIDEREAL_HOST_PORT=5000`
- **WHEN** a contributor runs `mise run instance-verify` and reads the disposable `app` container's environment with `docker inspect`
- **THEN** its `POSTGRES_PASSWORD` is not `shellsecret`, so the `database.url` that the app builds from its config file does not contain `shellsecret`
- **AND** the disposable instance publishes a host port other than 5000

#### Scenario: Sam's own instance is running

- **GIVEN** an instance that Sam started from the repo root with their own `.env` file and `sidereal.toml` file
- **WHEN** a contributor runs `mise run instance-verify`
- **THEN** the command exits with status 0
- **AND** Sam's containers keep their container IDs, and Sam's volumes still exist
- **AND** the image ID that `docker compose images -q app` prints for Sam's project is unchanged
- **AND** `git status --porcelain` and the contents of `.env` and `sidereal.toml` are unchanged

### Requirement: The development tasks run without mise

Each development task SHALL run one shell command line, or one POSIX `sh` script, that works without mise on `PATH`, once the tools it needs are installed. No script that a task runs SHALL start `mise` or `just`. `CONTRIBUTING.md` SHALL list, for each development task, the command or script that the task runs, for contributors without mise.

#### Scenario: The listed commands match the tasks

- **WHEN** a reviewer compares the command that `CONTRIBUTING.md` lists for each development task with the output of `mise tasks info <task> --json | jq -r '.run[]'`
- **THEN** each pair is the same command

#### Scenario: A contributor without mise runs the stack

- **GIVEN** a shell with no `mise` and no `just` on `PATH`, the hand-installed tools that `CONTRIBUTING.md` lists, a prepared PostgreSQL fixture, and no `.workspace/dev/sidereal.toml`
- **WHEN** the contributor runs, from the repo root, the command that `CONTRIBUTING.md` lists for `dev`
- **AND** opens `http://localhost:5173` once the server has built
- **THEN** the page shows `healthy`

#### Scenario: A contributor without mise runs the end-to-end suite

- **GIVEN** a shell with no `mise` and no `just` on `PATH`, the hand-installed tools that `CONTRIBUTING.md` lists, a prepared PostgreSQL fixture, and neither `DATABASE_URL` nor `SIDEREAL_DATABASE_URL` set
- **WHEN** the contributor runs, from the repo root, the command that `CONTRIBUTING.md` lists for `e2e`
- **THEN** the command exits with status 0

### Requirement: The end-to-end suite runs on its own throwaway stack

`mise run e2e` SHALL run the browser tests against a stack it starts for that run only: a new database made through the fixture's test role, named with the prefix `sidereal_test_e2e_`, a new temporary storage folder, and its own server and web shell on ports other than 5000 and 5173. It SHALL NOT reuse a running server or web shell. Its server SHALL take its settings from a `sidereal.toml` in the run folder, passed with `--config`, with the eight override variables removed from its environment.

#### Scenario: A contributor's running stack is left alone

- **GIVEN** a contributor has `mise run dev` running against the fixture's runtime database, with a claimed instance and one uploaded image
- **WHEN** the contributor runs `mise run e2e` and it exits with status 0
- **THEN** the runtime database's users, sessions, Assets and Asset versions are the same as before the run
- **AND** the `mise run dev` server and web shell are still the processes that answer on ports 5000 and 5173

#### Scenario: An inherited database URL is ignored

- **GIVEN** an empty decoy database made through the fixture's test role, and a folder path outside the run folder that does not exist
- **WHEN** a contributor runs `mise run e2e` with `DATABASE_URL` and `SIDEREAL_DATABASE_URL` both set to the decoy database's URL, and `STORAGE_ROOT` and `SIDEREAL_STORAGE_ROOT` both set to that folder path
- **THEN** the run exits with status 0, and the decoy database still holds no `_sqlx_migrations` table and no other table
- **AND** that folder path still does not exist after the run

# dev-commands Specification

## Purpose

The tasks in `mise.toml` run the server, the web shell and the database fixture for development, and the gate: the checks every pull request must pass.

## Requirements

### Requirement: The web shell runs on its own

`mise run web` SHALL install the web shell's dependencies from `web/pnpm-lock.yaml`, then start the web shell's dev server. It SHALL NOT change `web/pnpm-lock.yaml`. It SHALL stop with an error when the lockfile does not match `web/package.json`.

#### Scenario: Dependencies are not installed yet

- **WHEN** `web/node_modules` does not exist and a contributor runs `mise run web`
- **THEN** the web shell's dev server starts on port 5173

#### Scenario: The lockfile is out of date

- **WHEN** a contributor adds a dependency to `web/package.json` without updating `web/pnpm-lock.yaml`, then runs `mise run web`
- **THEN** the command exits with a non-zero status before the dev server starts
- **AND** `git diff --exit-code web/pnpm-lock.yaml` exits with status 0

### Requirement: The web gate fails on any web check error

`mise run check-web` SHALL install the web shell's dependencies from `web/pnpm-lock.yaml`, then run six checks on `web/`: a type check, a lint, a format check, a lint of `DESIGN.md`, a token drift check, and the unit tests.

`mise run check-web` SHALL exit with a non-zero status when any check fails, or when the lockfile does not match `web/package.json`. It SHALL NOT change any file that git tracks.

#### Scenario: The web shell is clean

- **WHEN** a contributor runs `mise run check-web` at the repo root on an unchanged checkout
- **THEN** the command exits with status 0
- **AND** `git status --porcelain` prints nothing afterwards

#### Scenario: Dependencies are not installed yet

- **WHEN** `web/node_modules` does not exist and a contributor runs `mise run check-web`
- **THEN** the command installs the dependencies, runs the six checks, and exits with status 0

#### Scenario: The lockfile is out of date

- **WHEN** a tester adds a dependency to `web/package.json` without updating `web/pnpm-lock.yaml`, then runs `mise run check-web`
- **THEN** the command exits with a non-zero status
- **AND** `git diff --exit-code web/pnpm-lock.yaml` exits with status 0

#### Scenario: The full gate stops on a web error

- **WHEN** a tester makes any change above that fails `mise run check-web`, then runs `mise run check`
- **THEN** `mise run check` exits with a non-zero status

### Requirement: The web gate checks types, lint rules and formatting

The type check SHALL cover every TypeScript file in `web/`, including config files, scripts, and test files.
The lint SHALL include rules which read TypeScript types, and rules for React components and hooks.
The format check SHALL fail when any file differs from the formatter's output.

#### Scenario: A type error in app code

- **WHEN** a tester assigns a number to a `string` variable in a file under `web/src/`, then runs `mise run check-web`
- **THEN** the command exits with a non-zero status

#### Scenario: A type error in a config file

- **WHEN** a tester assigns a number to a `string` variable in `web/vite.config.ts`, then runs `mise run check-web`
- **THEN** the command exits with a non-zero status

#### Scenario: A type error in a script

- **WHEN** a tester assigns a number to a `string` variable in a file under `web/scripts/`, then runs `mise run check-web`
- **THEN** the command exits with a non-zero status

#### Scenario: A promise is left unhandled

- **WHEN** a tester adds, in a file under `web/src/`, a call to an async function whose result is not awaited, returned, or marked with `void`
- **AND** runs `mise run check-web`
- **THEN** the command exits with a non-zero status

#### Scenario: A hook is called conditionally

- **WHEN** a tester moves a `useState` call in a component under `web/src/` inside an `if` block, then runs `mise run check-web`
- **THEN** the command exits with a non-zero status

#### Scenario: A file is not formatted

- **WHEN** a tester adds a blank line with trailing spaces to a file under `web/src/`, then runs `mise run check-web`
- **THEN** the command exits with a non-zero status
- **AND** the file still has the trailing spaces

### Requirement: The web gate checks DESIGN.md, the tokens and the unit tests

The lint of `DESIGN.md` SHALL use the DESIGN.md specification's linter.
The token drift check SHALL fail when `web/src/styles/tokens.css` does not match `DESIGN.md`.
The unit tests SHALL include the contrast test for `DESIGN.md`.

#### Scenario: A unit test fails

- **WHEN** a tester changes a unit test's expected state from `healthy` to `checking`, then runs `mise run check-web`
- **THEN** the command exits with a non-zero status

### Requirement: Each web check has its own script

`web/package.json` SHALL give each check its own script: `typecheck`, `lint`, `format:check`, `design:lint`, `tokens:check`, and `test`. A contributor can then run one check alone.

#### Scenario: The six scripts exist

- **WHEN** a reviewer runs `jq -r '.scripts | keys[]' web/package.json`
- **THEN** the output includes `typecheck`, `lint`, `format:check`, `design:lint`, `tokens:check`, and `test`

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

### Requirement: One task builds and verifies the Compose instance

`mise run instance-verify` SHALL build the app image and start a disposable instance from the root `compose.yml`.
It SHALL then run these checks, and SHALL exit with a non-zero status when any one fails:

- the `db` image in `compose.yml` equals the pin in `server/postgres-image.env`;
- the home page, `/healthz`, and `/readyz` return their documented answers;
- the `app` container runs as user ID 10001, and the `db` container publishes no host port.

#### Scenario: The instance is sound

- **GIVEN** a running Docker daemon
- **WHEN** a contributor runs `mise run instance-verify` on an unchanged checkout
- **THEN** the command exits with status 0
- **AND** `docker ps -a` and `docker volume ls` list nothing that belongs to the task's Compose project

#### Scenario: The web shell is missing from the image

- **WHEN** a tester removes the step that copies the built web shell into the image, then runs `mise run instance-verify`
- **THEN** the command exits with a non-zero status within 240 seconds of the image build ending
- **AND** `docker ps -a` and `docker volume ls` list nothing that belongs to the task's Compose project

#### Scenario: The PostgreSQL pins differ

- **WHEN** a tester changes the `db` image tag in `compose.yml`, then runs `mise run instance-verify`
- **THEN** the command exits with a non-zero status before it builds the image

#### Scenario: Docker is not running

- **WHEN** a contributor runs `mise run instance-verify` with no reachable Docker daemon
- **THEN** the command exits with a non-zero status, and its output names Docker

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

### Requirement: The volume check runs before any container is removed

`mise run instance-verify` SHALL run the volume check before it removes any container. A failed volume check then leaves no unnamed volume behind.

#### Scenario: The database volume is not kept

- **GIVEN** a saved copy of the output of `docker volume ls -q`
- **WHEN** a tester removes the `db` service's volume mount from `compose.yml`, then runs `mise run instance-verify`
- **THEN** the command exits with a non-zero status
- **AND** `docker ps -a` lists nothing that belongs to the task's Compose project
- **AND** `docker volume ls -q` lists no volume that the saved copy lacks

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

### Requirement: Each start of the instance check has 180 seconds

`mise run instance-verify` SHALL give each start at most 180 seconds to become healthy, after the image is built. It SHALL measure that time itself, stop a start that takes longer, and fail.

#### Scenario: The database never becomes healthy

- **WHEN** a tester changes the `db` service's health check command in `compose.yml` to `false`, then runs `mise run instance-verify`
- **THEN** the command exits with a non-zero status within 240 seconds of the image build ending
- **AND** `docker ps -a` and `docker volume ls` list nothing that belongs to the task's Compose project

### Requirement: The instance check stops before it starts on a bad setup

`mise run instance-verify` SHALL stop before it builds anything when Compose is older than release 2.20. Its output SHALL name the release it needs.
The task SHALL stop before it starts anything when its Compose project name already owns a container or a volume that this checkout did not create. It SHALL remove nothing in that case.

#### Scenario: Compose is too old

- **WHEN** a contributor runs `mise run instance-verify` with a Compose release older than 2.20
- **THEN** the command exits with a non-zero status, and its output names release 2.20
- **AND** `docker images` lists no image that belongs to the task's Compose project

#### Scenario: Another checkout owns the project name

- **GIVEN** a container that carries the task's Compose project label, created outside this checkout
- **WHEN** a contributor runs `mise run instance-verify`
- **THEN** the command exits with a non-zero status, and its output names the project
- **AND** that container still exists

### Requirement: One instance check runs per checkout at a time

Only one run of `mise run instance-verify` SHALL work on a checkout at a time. A second run in the same checkout SHALL exit with a non-zero status and change nothing.

#### Scenario: A second run starts in the same checkout

- **GIVEN** a run of `mise run instance-verify` that has started its disposable instance
- **WHEN** a contributor starts a second `mise run instance-verify` in the same checkout
- **THEN** the second command exits with a non-zero status within 10 seconds, and its output says a run is in progress
- **AND** the first run exits with status 0

### Requirement: The instance check removes what it made and stays out of the gate

`mise run instance-verify` SHALL remove its containers, network, volumes, and image when it ends, whether it passes or fails. It SHALL remove nothing that belongs to another Compose project.
`mise run check` SHALL NOT run the `instance-verify` task.

#### Scenario: The gate does not build the image

- **WHEN** a reviewer runs `mise tasks info check --json | jq -r '.run[].task'` at the repo root
- **THEN** the output is exactly four lines, in this order: `check-compose`, `check-openspec`, `check-server`, `check-web`
- **AND** `mise tasks info check --json` does not contain `instance-verify`

### Requirement: The OpenSpec gate fails on any validation error or warning

`mise run check-openspec` SHALL validate every spec under `openspec/specs/` and every active change under `openspec/changes/` in strict mode. It SHALL exit with a non-zero status when validation reports an error or a warning. A validation note that is neither an error nor a warning SHALL NOT fail it.

`mise run check` SHALL run `check-openspec` after `check-compose` and before `check-server`.

#### Scenario: The specs and changes are valid

- **WHEN** a contributor runs `mise run check-openspec` at the repo root on an unchanged checkout
- **THEN** the command exits with status 0
- **AND** `git status --porcelain` prints nothing

#### Scenario: A requirement has no scenario

- **WHEN** a tester deletes every scenario from one requirement in a spec under `openspec/specs/`, then runs `mise run check-openspec`
- **THEN** the command exits with a non-zero status, and its output names that spec

#### Scenario: A spec has only a warning

- **WHEN** a tester shortens one spec's Purpose section under `openspec/specs/` to the word `Short.`, then runs `mise run check-openspec`
- **THEN** the command exits with a non-zero status, and its output names that spec

#### Scenario: An active change is invalid

- **WHEN** a tester adds a requirement with no scenario to a delta spec in an active change under `openspec/changes/`, then runs `mise run check-openspec`
- **THEN** the command exits with a non-zero status, and its output names that change

#### Scenario: The full gate stops on an OpenSpec error

- **WHEN** a tester makes any change above that fails `mise run check-openspec`, then runs `mise run check`
- **THEN** `mise run check` exits with a non-zero status

#### Scenario: The full gate order

- **WHEN** a reviewer runs `mise tasks info check --json | jq -r '.run[].task'` at the repo root
- **THEN** `check-openspec` is the second of the four lines, after `check-compose` and before `check-server`

### Requirement: The OpenSpec gate runs unattended

`mise run check-openspec` SHALL NOT wait for input. It SHALL run the `openspec` CLI with usage telemetry turned off, and SHALL NOT change any file that git tracks.

#### Scenario: No terminal is attached

- **WHEN** a contributor runs `mise run check-openspec < /dev/null` at the repo root on an unchanged checkout
- **THEN** the command exits with status 0 without waiting for input

### Requirement: The gate runs its parts in order and stops at the first failure

`mise run check` SHALL run `check-compose`, then `check-openspec`, then `check-server`, then `check-web`, one at a time. When one part fails, `mise run check` SHALL start no later part, and SHALL exit with a non-zero status. When every part passes, it SHALL exit with status 0.

#### Scenario: The full gate order

- **WHEN** a reviewer runs `mise tasks info check --json | jq -r '.run[].task'` at the repo root
- **THEN** the output is exactly four lines, in this order: `check-compose`, `check-openspec`, `check-server`, `check-web`
- **AND** `mise tasks info check --json | jq '.depends | length'` prints `0`

#### Scenario: An early part fails

- **WHEN** a tester changes `scripts/compose-config-check.sh` so that it exits with status 1 as its first command, then runs `mise run check`
- **THEN** the command exits with a non-zero status
- **AND** its output contains no line that starts with `[check-openspec]`, `[check-server]` or `[check-web]`

#### Scenario: Every part passes

- **GIVEN** a prepared PostgreSQL fixture, with `TEST_DATABASE_URL` set to the URL `mise run db-test-url` prints
- **WHEN** a contributor runs `mise run check` at the repo root on an unchanged checkout
- **THEN** the command exits with status 0

### Requirement: mise tasks run the development commands

`mise.toml` SHALL define fifteen development tasks, for the database fixture, the server and the web shell, the end-to-end suite, the disposable deployment checks, and the clean-up of the Rust build output. A contributor runs each one as `mise run <task>` from the repo root.

Each task SHALL have a description, which `mise tasks ls` prints.

#### Scenario: The development tasks exist

- **WHEN** a reviewer runs `mise tasks ls --no-header` at the repo root
- **THEN** the output includes `db-up`, `db-down`, `db-clean`, `db-url`, `db-test-url`, `db-test-clean`, `db-tls`, `db-schema`, `server`, `web`, `dev`, `e2e`, `instance-verify`, `external-db-verify` and `target-clean`

#### Scenario: Every task says what it does

- **WHEN** a reviewer runs `mise tasks ls --json | jq -r '.[] | select((.description // "") == "") | .name'` at the repo root
- **THEN** the output is empty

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

### Requirement: No justfile and no v0.10.x tasks

The repo SHALL have no root `justfile`. `mise.toml` SHALL name no `just` tool, and `mise.lock` SHALL pin no `just` release. No mise task SHALL run or check the v0.10.x app, whose commands live on the `v0.x` branch.

#### Scenario: The justfile is gone

- **WHEN** a reviewer runs `git ls-files justfile Justfile .justfile` at the repo root
- **THEN** the output is empty

#### Scenario: mise installs no just

- **WHEN** a reviewer runs `mise ls --current --json | jq 'has("just")'` at the repo root
- **THEN** the output is `false`
- **AND** `mise.lock` has no `[[tools.just]]` entry

#### Scenario: A contributor runs an old v0 command

- **WHEN** a contributor runs `mise run v0-dev` or `mise run v0-frontend` at the repo root
- **THEN** the command exits with a non-zero status

#### Scenario: A reviewer reads the task names

- **WHEN** a reviewer runs `mise tasks ls --no-header` at the repo root
- **THEN** no task name starts with `v0` or `v2`

### Requirement: mise.toml defines the gate tasks

`mise.toml` SHALL define the gate as five tasks: `check-compose`, `check-openspec`, `check-server`, `check-web` and `check`. A contributor runs each one as `mise run <task>`.

#### Scenario: The five tasks exist

- **WHEN** a reviewer runs `mise tasks ls --no-header` at the repo root
- **THEN** the output includes `check-compose`, `check-openspec`, `check-server`, `check-web` and `check`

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

### Requirement: The end-to-end suite removes its stack and refuses a stack it cannot make

When a `mise run e2e` run ends, whether its tests pass or fail, it SHALL stop
whichever server it started is running, remove the run folder it made, which
holds the storage folder, and drop the database it made, attempting each step
even when an earlier one failed. When
the tests pass but cleanup fails, the run SHALL exit with a non-zero status
and name what it left behind. When it cannot make the database or the folder,
it SHALL exit with a non-zero status before any browser test runs.

#### Scenario: The run cleans up after a failure

- **WHEN** a browser test fails during `mise run e2e`
- **THEN** the command exits with a non-zero status
- **AND** afterwards the fixture holds no database that the run created, and the run's folder no longer exists

#### Scenario: The run is interrupted during a restart

- **WHEN** a `mise run e2e` run receives `SIGINT` while it is restarting its server
- **THEN** afterwards no server that the run started is running
- **AND** the run's folder no longer exists, and the fixture holds no database that the run created

#### Scenario: The throwaway database cannot be made

- **WHEN** the database fixture is not running and a contributor runs `mise run e2e`
- **THEN** the command exits with a non-zero status before Playwright starts any browser test

### Requirement: The end-to-end suite talks only to the server it started

When anything already accepts connections on a port that `mise run e2e`
needs, it SHALL exit with a non-zero status before any browser test runs. It
SHALL send HTTP requests to its server only after the server it started has
reported that it is listening on the chosen port and is still running.

#### Scenario: The server exits without reporting that it listens

- **WHEN** the runner's readiness wait watches a child that exits without printing `sidereal-server listening on`
- **THEN** the wait fails, and the runner sends no HTTP request to the chosen port

#### Scenario: The server reports another port

- **WHEN** the runner's readiness wait watches a running child that prints `sidereal-server listening on` with a port other than the chosen one
- **THEN** the wait does not succeed, and the runner sends no HTTP request to the chosen port

#### Scenario: Another process holds the server port

- **GIVEN** another process already accepts connections on the server port that `mise run e2e` chooses for this checkout
- **WHEN** a contributor runs `mise run e2e`
- **THEN** the command exits with a non-zero status before Playwright starts any browser test
- **AND** the other process receives no HTTP request from the run

### Requirement: The end-to-end runner owns and restarts its server

A `mise run e2e` run SHALL be the only owner of the servers it starts: each
one, including a server started for a restart, SHALL be the run's own child
process. A browser test SHALL ask the run to restart its server by sending it
`SIGUSR1`. The run's storage folder SHALL hold nothing but what the server
writes there.

#### Scenario: A browser test restarts the server

- **WHEN** a browser test sends `SIGUSR1` to the run during `mise run e2e`
- **THEN** the run stops its server, starts a new one as its own child with the same database and storage folder, and reports it ready only after the new server's listening line
- **AND** the storage folder holds no process or log file of the run

### Requirement: A task deletes the Rust build output once it is over a size limit

`mise run target-clean` SHALL measure the repo's `server/target/` folder. The folder's size is the disk space that `du -sk` reports for it, rounded up to whole MiB. When the folder is larger than the size limit, the task SHALL delete it. When the folder is at or under the limit, the task SHALL leave it in place. Either way it SHALL print the folder's size and the limit, in MiB, and exit with status 0.

#### Scenario: The folder is over the limit

- **GIVEN** a `server/target/` folder that holds a 2 MiB file of random data
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=1 mise run target-clean` at the repo root
- **THEN** the command exits with status 0
- **AND** `server/target/` no longer exists
- **AND** the output names the folder's size, the limit of 1 MiB, and that the folder was deleted

#### Scenario: The folder is under the limit

- **GIVEN** a `server/target/` folder that holds a 2 MiB file of random data
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=10 mise run target-clean` at the repo root
- **THEN** the command exits with status 0
- **AND** the 2 MiB file is still in `server/target/`
- **AND** the output names the folder's size, the limit of 10 MiB, and that the folder was kept

#### Scenario: The folder is at the limit

- **GIVEN** a `server/target/` folder that holds a 2 MiB file of random data
- **AND** `SIDEREAL_TARGET_LIMIT_MIB` set to the folder's size: the `du -sk` value for `server/target`, rounded up to whole MiB
- **WHEN** a contributor runs `mise run target-clean` at the repo root
- **THEN** the command exits with status 0
- **AND** the 2 MiB file is still in `server/target/`
- **AND** the output says that the folder was kept

#### Scenario: There is no build output

- **GIVEN** no `server/target/` folder
- **WHEN** a contributor runs `mise run target-clean` at the repo root
- **THEN** the command exits with status 0
- **AND** the output says there is nothing to delete

### Requirement: The clean-up task stops safely when it cannot measure or delete the folder

When `mise run target-clean` cannot measure the `server/target/` folder, the task SHALL delete nothing and exit with a non-zero status. When deleting the folder fails, the task SHALL exit with a non-zero status, and its error output SHALL say that the folder may be partly deleted.

#### Scenario: The size cannot be measured

- **GIVEN** a `server/target/` folder that holds a 2 MiB file of random data
- **AND** a `du` command first on `PATH` that exits with a non-zero status
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=1 mise run target-clean` at the repo root
- **THEN** the command exits with a non-zero status
- **AND** the 2 MiB file is still in `server/target/`

#### Scenario: The folder cannot be deleted

- **GIVEN** a `server/target/` folder that holds a 2 MiB file of random data
- **AND** an `rm` command first on `PATH` that exits with a non-zero status
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=1 mise run target-clean` at the repo root
- **THEN** the command exits with a non-zero status
- **AND** the error output says that the folder may be partly deleted

### Requirement: Contributors can change the clean-up size limit

The size limit of `mise run target-clean` SHALL be 4096 MiB. A contributor SHALL be able to set another limit, as a whole number of MiB of at most 15 digits after leading zeros, in the `SIDEREAL_TARGET_LIMIT_MIB` environment variable. When that variable holds anything else, the task SHALL delete nothing and exit with a non-zero status.

#### Scenario: The default limit

- **GIVEN** a `server/target/` folder that holds a 2 MiB file of random data, and no `SIDEREAL_TARGET_LIMIT_MIB` in the environment
- **WHEN** a contributor runs `mise run target-clean` at the repo root
- **THEN** the output names a limit of 4096 MiB
- **AND** the 2 MiB file is still in `server/target/`

#### Scenario: The limit is not a whole number

- **GIVEN** a `server/target/` folder that holds a 2 MiB file of random data
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=2G mise run target-clean` at the repo root
- **THEN** the command exits with a non-zero status
- **AND** the error output names `SIDEREAL_TARGET_LIMIT_MIB`
- **AND** the 2 MiB file is still in `server/target/`

#### Scenario: The limit has more than 15 digits

- **GIVEN** a `server/target/` folder that holds a 2 MiB file of random data
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=1234567890123456 mise run target-clean` at the repo root
- **THEN** the command exits with a non-zero status
- **AND** the error output names `SIDEREAL_TARGET_LIMIT_MIB`
- **AND** the 2 MiB file is still in `server/target/`

### Requirement: The clean-up task deletes only this checkout's build folder

`mise run target-clean` SHALL delete nothing but the repo's own `server/target/` folder. It SHALL ignore `CARGO_TARGET_DIR` and any Cargo setting that moves the build output elsewhere. When `server` or `server/target` is a symbolic link, the task SHALL delete nothing and exit with a non-zero status.

#### Scenario: A personal build folder elsewhere is left alone

- **GIVEN** no `server/target/` folder, and `CARGO_TARGET_DIR` set to another folder that holds a 2 MiB file of random data
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=1 mise run target-clean` at the repo root
- **THEN** the command exits with status 0
- **AND** the 2 MiB file is still in the folder that `CARGO_TARGET_DIR` names

#### Scenario: The build folder is a link

- **GIVEN** `server/target` is a symbolic link to another folder that holds a 2 MiB file of random data
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=1 mise run target-clean` at the repo root
- **THEN** the command exits with a non-zero status
- **AND** the link and the 2 MiB file both still exist

#### Scenario: The server folder is a link

- **GIVEN** `server` is a symbolic link to another checkout's `server` folder, whose `server/target/` holds a 2 MiB file of random data
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=1 mise run target-clean` at the repo root
- **THEN** the command exits with a non-zero status
- **AND** the link and the 2 MiB file both still exist

### Requirement: The clean-up task refuses mount points

When `server`, `server/target`, or any folder inside `server/target`, is a mount point, `mise run target-clean` SHALL delete nothing and exit with a non-zero status. The task SHALL find mount points in the system mount table, which `mount` prints. When it cannot read that table, or when the folder's physical path holds a space, tab, newline or backslash, which `mount` prints escaped, the task SHALL delete nothing and exit with a non-zero status.

#### Scenario: The build folder is a mount point

- **GIVEN** a `server/target/` folder that holds a 2 MiB file of random data
- **AND** a `mount` command first on `PATH` whose output lists the physical path of `server/target` as a mount point
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=1 mise run target-clean` at the repo root
- **THEN** the command exits with a non-zero status
- **AND** the 2 MiB file is still in `server/target/`

#### Scenario: A folder inside the build folder is a mount point

- **GIVEN** a `server/target/` folder that holds a 2 MiB file of random data
- **AND** a `mount` command first on `PATH` whose output lists the physical path of `server/target/debug/cache` as a mount point
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=1 mise run target-clean` at the repo root
- **THEN** the command exits with a non-zero status
- **AND** the 2 MiB file is still in `server/target/`

#### Scenario: The server folder is a mount point

- **GIVEN** a `server/target/` folder that holds a 2 MiB file of random data
- **AND** a `mount` command first on `PATH` whose output lists the physical path of `server` as a mount point
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=1 mise run target-clean` at the repo root
- **THEN** the command exits with a non-zero status
- **AND** the 2 MiB file is still in `server/target/`

#### Scenario: The mount table cannot be read

- **GIVEN** a `server/target/` folder that holds a 2 MiB file of random data
- **AND** a `mount` command first on `PATH` that exits with a non-zero status
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=1 mise run target-clean` at the repo root
- **THEN** the command exits with a non-zero status
- **AND** the 2 MiB file is still in `server/target/`

#### Scenario: The build folder's path holds a space

- **GIVEN** a repo checkout inside a folder whose name holds a space, with a `server/target/` folder that holds a 2 MiB file of random data
- **WHEN** a contributor runs `SIDEREAL_TARGET_LIMIT_MIB=1 mise run target-clean` at the repo root
- **THEN** the command exits with a non-zero status
- **AND** the 2 MiB file is still in `server/target/`

### Requirement: The gate does not clean the build output

`mise run check` SHALL NOT run the `target-clean` task, so a gate run never deletes build output.

#### Scenario: The gate does not run the clean-up

- **WHEN** a reviewer runs `mise tasks info check --json` at the repo root
- **THEN** the output does not contain `target-clean`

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

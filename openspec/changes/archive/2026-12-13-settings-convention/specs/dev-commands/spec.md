## MODIFIED Requirements

### Requirement: One command runs the server and the web shell

`mise run dev` SHALL start the server and the web shell together against a prepared database configured through `SIDEREAL_DATABASE_URL`. One interrupt, such as Ctrl-C, SHALL stop both. When either one exits, `mise run dev` SHALL stop the other and exit. It SHALL exit with a non-zero status when either one failed. `mise run dev` SHALL NOT clear the terminal, so earlier output, such as a cargo error, stays visible.

#### Scenario: A fresh clone runs the stack

- **WHEN** a contributor clones the repo and prepares PostgreSQL with `mise run db-up`
- **AND** configures `SIDEREAL_DATABASE_URL` and runs `mise run dev` at the repo root
- **AND** opens `http://localhost:5173` once the server has built
- **THEN** the page shows `healthy`
- **AND** the repo root still has no `node_modules` folder

#### Scenario: Ctrl-C stops the whole stack

- **GIVEN** a prepared compatible database and configured `SIDEREAL_DATABASE_URL`
- **WHEN** `mise run dev` is running and the contributor presses Ctrl-C
- **THEN** `mise run dev` exits with status 130
- **AND** within 5 seconds nothing listens on port 5000 or port 5173
- **AND** nothing that `mise run dev` started is still running, including a process whose parent exited before the interrupt

#### Scenario: The terminal keeps earlier output

- **GIVEN** a prepared compatible database and configured `SIDEREAL_DATABASE_URL`
- **WHEN** a tester runs `script -qc 'mise run dev' dev.log` at the repo root on Linux
- **AND** stops it with Ctrl-C after the web shell's dev server listens on port 5173
- **THEN** `dev.log` contains none of these escape sequences: `ESC [ 2 J`, `ESC [ 0 J`, `ESC [ J`, or `ESC c`

#### Scenario: The web shell fails to start

- **GIVEN** a prepared compatible database and configured `SIDEREAL_DATABASE_URL`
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

`mise run db-url` SHALL report the runtime fixture connection URL for the selected worktree project and loopback port.
`mise run db-test-url` SHALL report its separate test-role URL.
Both tasks SHALL use only fixture credentials and SHALL NOT read or print production `SIDEREAL_DATABASE_URL`.
Operator guidance SHALL show exporting these values before running development and test commands.

#### Scenario: Fixture URLs match the selected port
- **WHEN** a contributor selects a fixture port and runs `mise run db-url` and `mise run db-test-url`
- **THEN** both URLs use that port, their distinct documented roles, and explicit `sslmode=disable`

#### Scenario: Production configuration stays private
- **WHEN** a contributor runs either URL task with a distinctive production `SIDEREAL_DATABASE_URL` in the environment
- **THEN** the output contains only the fixture URL and no part of that production connection string

### Requirement: The instance check covers the password, storage, retention and logs

`mise run instance-verify` SHALL also run these checks, and SHALL exit with a non-zero status when any one fails:

- Compose refuses to start without `POSTGRES_PASSWORD`;
- the app user can write to the storage volume;
- the `db` container keeps its data in the project's named database volume;
- the migration records are identical after `docker compose down` and a new start;
- the container logs do not contain a generated password, after a successful start and after a failed database login.

#### Scenario: The app logs its connection URL

- **WHEN** a tester changes the app so that it writes its `SIDEREAL_DATABASE_URL` to the log when it starts, then runs `mise run instance-verify`
- **THEN** the command exits with a non-zero status

### Requirement: The instance check keeps to its own project and settings

`mise run instance-verify` SHALL use its own Compose project name, its own image tag, its own generated password, and its own host port.
It SHALL NOT read or change the `.env` file at the repo root. `POSTGRES_PASSWORD` and `SIDEREAL_HOST_PORT` values in the caller's shell SHALL NOT reach the disposable instance, and neither SHALL the value of any old setting name that the `settings` capability lists. Compose may still put an old name in the container as an empty marker.

#### Scenario: The caller's shell holds conflicting settings

- **GIVEN** a shell that exports `POSTGRES_PASSWORD=shellsecret` and `SIDEREAL_HOST_PORT=5000`
- **WHEN** a contributor runs `mise run instance-verify` and reads the disposable `app` container's environment with `docker inspect`
- **THEN** its `SIDEREAL_DATABASE_URL` does not contain `shellsecret`
- **AND** the disposable instance publishes a host port other than 5000

#### Scenario: The caller's shell holds an old setting name

- **GIVEN** a shell that exports `SIDEREAL_PORT=5000` and `DATABASE_URL=postgres://elsewhere.invalid/x`
- **WHEN** a contributor runs `mise run instance-verify`
- **THEN** the command exits with status 0
- **AND** `docker inspect` of the disposable `app` container shows `SIDEREAL_PORT` and `DATABASE_URL` absent or empty in its environment

#### Scenario: Sam's own instance is running

- **GIVEN** an instance that Sam started from the repo root with their own `.env` file
- **WHEN** a contributor runs `mise run instance-verify`
- **THEN** the command exits with status 0
- **AND** Sam's containers keep their container IDs, and Sam's volumes still exist
- **AND** the image ID that `docker compose images -q app` prints for Sam's project is unchanged
- **AND** `git status --porcelain` and the contents of `.env` are unchanged

### Requirement: The development tasks run without mise

Each development task SHALL run one shell command line, or one POSIX `sh` script, that works without mise on `PATH`, once the tools it needs are installed. No script that a task runs SHALL start `mise` or `just`. `CONTRIBUTING.md` SHALL list, for each development task, the command or script that the task runs, for contributors without mise.

#### Scenario: The listed commands match the tasks

- **WHEN** a reviewer compares the command that `CONTRIBUTING.md` lists for each development task with the output of `mise tasks info <task> --json | jq -r '.run[]'`
- **THEN** each pair is the same command

#### Scenario: A contributor without mise runs the stack

- **GIVEN** a shell with no `mise` and no `just` on `PATH`, the hand-installed tools that `CONTRIBUTING.md` lists, a prepared PostgreSQL fixture, and `SIDEREAL_DATABASE_URL` set to the fixture's runtime URL
- **WHEN** the contributor runs, from the repo root, the command that `CONTRIBUTING.md` lists for `dev`
- **AND** opens `http://localhost:5173` once the server has built
- **THEN** the page shows `healthy`

#### Scenario: A contributor without mise runs the end-to-end suite

- **GIVEN** a shell with no `mise` and no `just` on `PATH`, the hand-installed tools that `CONTRIBUTING.md` lists, a prepared PostgreSQL fixture, and no `SIDEREAL_DATABASE_URL` set
- **WHEN** the contributor runs, from the repo root, the command that `CONTRIBUTING.md` lists for `e2e`
- **THEN** the command exits with status 0

### Requirement: The end-to-end suite runs on its own throwaway stack

`mise run e2e` SHALL run the browser tests against a stack it starts for that
run only: a new database made through the fixture's test role, named with the
prefix `sidereal_test_e2e_`, a new temporary storage folder, and its own server
and web shell on ports other than 5000 and 5173. It SHALL NOT reuse a running
server or web shell, and SHALL ignore an inherited `SIDEREAL_DATABASE_URL` and
`SIDEREAL_STORAGE_ROOT`, and any inherited old setting name that the `settings`
capability lists.

#### Scenario: A contributor's running stack is left alone

- **GIVEN** a contributor has `mise run dev` running against the fixture's runtime database, with a claimed instance and one uploaded image
- **WHEN** the contributor runs `mise run e2e` and it exits with status 0
- **THEN** the runtime database's users, sessions, Assets and Asset versions are the same as before the run
- **AND** the `mise run dev` server and web shell are still the processes that answer on ports 5000 and 5173

#### Scenario: An inherited database URL is ignored

- **WHEN** a contributor runs `SIDEREAL_DATABASE_URL=<the fixture's runtime URL> mise run e2e`
- **THEN** the server that the run starts uses a database whose name starts with `sidereal_test_e2e_`, not the runtime database

#### Scenario: An inherited old setting name is ignored

- **WHEN** a contributor runs `DATABASE_URL=<the fixture's runtime URL> STORAGE_ROOT=/tmp mise run e2e`
- **THEN** the server that the run starts does not refuse to start, and the run exits with status 0

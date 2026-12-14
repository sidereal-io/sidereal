<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## ADDED Requirements

### Requirement: The repo tracks an example config file and ignores Sam's copy

The repo root SHALL hold `sidereal.example.toml`, which a bundled install can use with no edits. It SHALL set `http.web_root` to `/usr/share/sidereal/web`, `storage.root` to `/var/lib/sidereal/storage`, and `database.url` to `postgres://sidereal:${POSTGRES_PASSWORD}@db:5432/sidereal?sslmode=disable`. It SHALL not set `http.port`, and SHALL show the access lists and a `${file:/path}` reference only in comments. Git SHALL track it and ignore `sidereal.toml`.

#### Scenario: Git ignores Sam's config file

- **WHEN** a reviewer runs `git check-ignore sidereal.toml` at the repo root
- **THEN** the command exits with status 0
- **AND** `git ls-files sidereal.example.toml` prints `sidereal.example.toml`

#### Scenario: The example file holds the bundled settings

- **WHEN** a reviewer reads `sidereal.example.toml` with `yq -p toml`
- **THEN** `.http.web_root` is `/usr/share/sidereal/web`
- **AND** `.storage.root` is `/var/lib/sidereal/storage`
- **AND** `.database.url` is `postgres://sidereal:${POSTGRES_PASSWORD}@db:5432/sidereal?sslmode=disable`
- **AND** `.http.port`, `.http.trusted_proxies` and `.http.allowed_origins` are all `null`

#### Scenario: The example file shows the access settings

- **WHEN** a reviewer runs `grep -E '^# *(trusted_proxies|allowed_origins) *= *\[' sidereal.example.toml`
- **THEN** the output holds one line for `trusted_proxies` and one for `allowed_origins`

### Requirement: The image ships the example config file as its default

The app image SHALL hold a copy of `sidereal.example.toml` at `/etc/sidereal/sidereal.toml`, the server's default config file path.
The file SHALL be owned by root. The app user, ID 10001, SHALL be able to read it and SHALL NOT be able to write it.

#### Scenario: The default file equals the example

- **GIVEN** a built app image
- **WHEN** a tester copies `/etc/sidereal/sidereal.toml` out of the image and compares it with `sidereal.example.toml` using `cmp`
- **THEN** `cmp` exits with status 0

#### Scenario: The app user can read but not change the default file

- **GIVEN** a built app image
- **WHEN** a tester runs `sh -c 'test -r /etc/sidereal/sidereal.toml && ! test -w /etc/sidereal/sidereal.toml'` in a container of that image as user 10001
- **THEN** the command exits with status 0

### Requirement: The image sets no setting in its environment

The app image SHALL set no setting and no setting's override variable in its `ENV`. It SHALL NOT set `PORT`, `WEB_ROOT`, `STORAGE_ROOT` or `DATABASE_URL`.
The container SHALL listen on port 5000, the default of `http.port`. The image's health check SHALL ask `http://localhost:5000/readyz`.

#### Scenario: The image environment holds no setting

- **GIVEN** a built app image
- **WHEN** a tester reads its `Config.Env` with `docker image inspect`
- **THEN** no entry starts with `PORT=`, `WEB_ROOT=`, `STORAGE_ROOT=`, `DATABASE_URL=` or `SIDEREAL_`

#### Scenario: The health check asks the fixed port

- **GIVEN** a built app image
- **WHEN** a tester reads its `Config.Healthcheck.Test` with `docker image inspect`
- **THEN** the command contains `http://localhost:5000/readyz`
- **AND** it names no variable

### Requirement: Compose mounts Sam's config file read-only

The shared app definition `compose.app.yml` SHALL bind-mount `./sidereal.toml` from the Compose project directory at `/etc/sidereal/sidereal.toml`, read-only, in long syntax with `create_host_path: false`. The bundled and external entries SHALL both inherit this mount.
When `./sidereal.toml` is missing, `docker compose up` SHALL fail before the app container starts, and SHALL NOT create `./sidereal.toml`.

#### Scenario: Both entries mount the config file

- **WHEN** a tester resolves `compose.yml` and then `compose.external-db.yml` with `docker compose config --format json`, and selects the `app` volume whose `target` is `/etc/sidereal/sidereal.toml`
- **THEN** in both, that volume has `type` `bind`, `source` equal to `sidereal.toml` in the Compose project directory, and `read_only` `true`
- **AND** its `bind.create_host_path` is `false`

#### Scenario: Sam has not copied the example file

- **GIVEN** a Compose project name that owns no container
- **AND** a `.env` file that sets `POSTGRES_PASSWORD` to a hex string, and no `sidereal.toml` in the project directory
- **WHEN** Sam runs bundled mode with `docker compose up -d` under that project name
- **THEN** the command exits with a non-zero status
- **AND** `docker compose ps -a -q app` under that project name prints nothing
- **AND** no file or folder named `sidereal.toml` exists in the project directory

### Requirement: Compose passes only the database password to the app

No setting's value SHALL reach the app container through its environment. The only variable Compose SHALL set in the `app` service's `environment` is the mode's password variable: `POSTGRES_PASSWORD` in bundled mode, and `DATABASE_PASSWORD`, empty when unset, in external mode. `sidereal.toml` references it inside `database.url`, so the password stays in the private `.env`. No other variable in `.env` or the shell SHALL reach the app container.

#### Scenario: Bundled mode passes one variable

- **GIVEN** a `.env` file that sets `POSTGRES_PASSWORD` to a hex string
- **WHEN** a tester runs `docker compose config --format json` and reads the keys of `.services.app.environment`
- **THEN** the keys are exactly `["POSTGRES_PASSWORD"]`

#### Scenario: External mode passes one variable

- **GIVEN** a `.env` file that sets `DATABASE_PASSWORD` to a distinctive hex string
- **WHEN** a tester resolves `compose.external-db.yml` with `docker compose config --format json` and reads the keys of `.services.app.environment`
- **THEN** the keys are exactly `["DATABASE_PASSWORD"]`

#### Scenario: External mode resolves without a password

- **GIVEN** no `DATABASE_PASSWORD` in the environment or `.env`
- **WHEN** a tester resolves `compose.external-db.yml` with `docker compose config --format json`
- **THEN** the command exits successfully, and `.services.app.environment.DATABASE_PASSWORD` is an empty string

#### Scenario: Exported settings do not reach the app

- **GIVEN** a shell that exports `DATABASE_URL`, `STORAGE_ROOT`, `WEB_ROOT`, `PORT`, `SIDEREAL_TRUSTED_PROXIES`, `SIDEREAL_ALLOWED_ORIGINS`, `SIDEREAL_DATABASE_URL` and `SIDEREAL_HTTP_TRUSTED_PROXIES`, each with a distinctive value
- **WHEN** a tester resolves the bundled and the external entry with `docker compose config --format json`
- **THEN** the `app` service's `environment` names none of those variables in either entry
- **AND** the output holds none of those distinctive values

### Requirement: The guide tells the operator to create the config file

The installation guide `docs/install.md` SHALL cover these points:

- that Sam copies `sidereal.example.toml` to `sidereal.toml` once, in the same step that copies `.env.example` to `.env`, and that a bundled install needs no edits to it;
- the error Compose prints when `sidereal.toml` is missing, and that copying the example file fixes it.

#### Scenario: The guide gives the copy command

- **WHEN** a reviewer reads the section of `docs/install.md` whose heading contains `Create your settings file`
- **THEN** it holds both `cp .env.example .env` and `cp sidereal.example.toml sidereal.toml`

#### Scenario: The guide explains the missing-file error

- **WHEN** a reviewer reads the troubleshooting section of `docs/install.md`
- **THEN** it names `sidereal.toml` and says to run `cp sidereal.example.toml sidereal.toml` when Compose reports the missing mount source

### Requirement: The guide makes .env private

`docs/install.md` SHALL tell Sam to run `chmod 600 .env` before writing a password into it. `.env` holds the password in both modes, and a copy made under the usual `022` umask is readable by every local user.

#### Scenario: The guide gives the chmod command

- **WHEN** a reviewer reads the section of `docs/install.md` whose heading contains `Create your settings file`
- **THEN** it holds `chmod 600 .env`, before the step that writes the password

### Requirement: The guide states the config file's limits in a Compose install

The installation guide `docs/install.md` SHALL cover these points:

- that a Compose install does not set `http.port`, and that Sam changes `SIDEREAL_HOST_PORT` in `.env` to use another host port;
- that `sidereal.toml` must stay readable by the container's user 10001 and so holds no secret: each mode's password stays in `.env`, and `database.url` references it.

#### Scenario: The guide warns against setting the port

- **WHEN** a reviewer reads `docs/install.md`
- **THEN** it says not to set `http.port` in a Compose install
- **AND** it names `SIDEREAL_HOST_PORT` as the way to change the host port

#### Scenario: The guide states who must read the file

- **WHEN** a reviewer reads `docs/install.md`
- **THEN** it says `sidereal.toml` must stay readable by user `10001`
- **AND** its external-database section keeps the password in `.env` as `DATABASE_PASSWORD` and shows `${DATABASE_PASSWORD}` inside `database.url`

### Requirement: The guide backs up the config file

`docs/install.md` SHALL say that `sidereal.toml` is kept with `.env` and is backed up with it and both data locations, and that a secret file it references is backed up and restored with owner-only permissions.

#### Scenario: The guide backs up the config file

- **WHEN** a reviewer reads the backup advice in the installation guide
- **THEN** it says to back up `.env`, `sidereal.toml` and both data locations together
- **AND** it says that an external install restored without its `sidereal.toml` loses its database address, certificate settings, trusted proxies and allowed origins

## MODIFIED Requirements

### Requirement: One command starts the app and PostgreSQL

The repo root SHALL hold a `compose.yml` that defines two services: `app` and `db`.
`docker compose up -d --build --wait` SHALL build the app image and start both services.
It SHALL exit with status 0 once both are healthy.
The `app` service SHALL start only after the `db` service is healthy.

#### Scenario: A first start reaches readiness

- **GIVEN** a `.env` file that sets `POSTGRES_PASSWORD` to a hex string
- **AND** a `sidereal.toml` that is an unchanged copy of `sidereal.example.toml`
- **WHEN** Sam runs `docker compose up -d --build --wait` at the repo root
- **THEN** the command exits with status 0
- **AND** `curl -s http://localhost:5000/readyz` prints `{"status":"ready"}`

#### Scenario: The app starts once on new volumes

- **WHEN** a first start on new volumes has reached readiness
- **AND** a tester reads the `app` container's `RestartCount` with `docker inspect`
- **THEN** the value is `0`

### Requirement: The app connects and migrates through the foundation's startup path

The `app` service SHALL connect to the `db` service with the `database.url` setting from the example config file, which names the host `db` and `sslmode=disable`.
The app SHALL apply migrations through the foundation's startup path. The Compose file SHALL run no other migration step.
Storage initialization SHALL run during app startup without a separate command.

#### Scenario: The database holds the initial migration

- **WHEN** a first start has reached readiness
- **AND** a tester counts the rows of `_sqlx_migrations` where `success` is true, through `docker compose exec db psql`
- **THEN** the count is 6

### Requirement: The example settings file lists every setting

The repo SHALL hold `.env.example`. It SHALL list `POSTGRES_PASSWORD` and `DATABASE_PASSWORD`, both empty, the `COMPOSE_*` names Sam may set, and the host settings `SIDEREAL_HOST_PORT`, `SIDEREAL_HOST_BIND_ADDRESS`, `SIDEREAL_HOST_STORAGE_PATH`, `SIDEREAL_HOST_DATABASE_PATH` and `SIDEREAL_HOST_DATABASE_TLS_PATH`, saying which mode needs each. It SHALL NOT assign a config file setting or a host setting's old name. Git SHALL ignore `.env`.

#### Scenario: Git ignores the settings file

- **WHEN** a reviewer runs `git check-ignore .env` at the repo root
- **THEN** the command exits with status 0

#### Scenario: The example lists every host setting

- **WHEN** a reviewer runs `grep -E '^#?SIDEREAL_HOST_(PORT|BIND_ADDRESS|STORAGE_PATH|DATABASE_PATH|DATABASE_TLS_PATH)=' .env.example`
- **THEN** the output holds at least one line for each of the five host settings

#### Scenario: The example assigns no old name

- **WHEN** a reviewer runs `grep -E '^#?(DATABASE_URL|WEB_ROOT|STORAGE_ROOT|PORT|SIDEREAL_TRUSTED_PROXIES|SIDEREAL_ALLOWED_ORIGINS|SIDEREAL_PORT|SIDEREAL_BIND_ADDRESS|SIDEREAL_STORAGE_PATH|SIDEREAL_DATABASE_PATH|SIDEREAL_DATABASE_TLS_PATH)=' .env.example`
- **THEN** the command prints nothing

### Requirement: The server serves the built web shell from a configured folder

The server SHALL read the optional `http.web_root` setting, which names a folder of built web shell files.
With `http.web_root` set, the server SHALL answer `GET` and `HEAD` requests with the matching file under that folder, except at an asset page address, which the requirement "An asset page address is reserved in the web root" covers. It SHALL answer `/` with `index.html`.
Without `http.web_root`, the server SHALL serve no files and SHALL answer as it did before this change.

#### Scenario: The home page loads

- **GIVEN** a server running with `http.web_root` set to a built web shell
- **WHEN** a tester runs `curl -si http://localhost:5000/`
- **THEN** the status is 200
- **AND** the `Content-Type` header starts with `text/html`
- **AND** the body equals the `index.html` file in the `http.web_root` folder

#### Scenario: The setting is absent

- **WHEN** Sam starts the server without `http.web_root` and a tester requests `GET /`
- **THEN** the status is 404
- **AND** `GET /healthz` still returns `200 {"status":"ok"}`

### Requirement: The web shell answers 404 for folders and unknown paths

The server SHALL answer 404 for any path other than `/` or an asset page address that names a folder, with or without a trailing slash. It SHALL NOT redirect such a path, and SHALL NOT answer it with that folder's `index.html`.
The server SHALL answer 404 for a path that matches no file, except an asset page address, which the requirement "The web shell answers an asset page address with index.html" covers. It SHALL NOT answer any other unknown path with `index.html`.

#### Scenario: An unknown path is not found

- **GIVEN** a server running with `http.web_root` set to a built web shell
- **WHEN** a tester requests `GET /no-such-page`
- **THEN** the status is 404
- **AND** the body does not equal `index.html`

#### Scenario: A request names a folder

- **GIVEN** a server running with `http.web_root` set to a built web shell that holds an `assets` folder
- **AND** a tester has added the file `assets/index.html` to it
- **WHEN** a tester runs `curl -si http://localhost:5000/assets` and `curl -si http://localhost:5000/assets/`
- **THEN** both statuses are 404
- **AND** neither response has a `Location` header
- **AND** neither body names a file in that folder

### Requirement: An API path is never a web shell path

A path under `/api` is not a web shell path. The API SHALL answer it, as the requirement "The app exposes only static files and health probes" says, and never with a file from the `http.web_root` folder.

#### Scenario: An API path does not fall back to the web shell

- **GIVEN** a server running with `http.web_root` set to a built web shell
- **WHEN** a tester requests `GET /api/assets` with no cookie
- **THEN** the status is 401
- **AND** the body does not equal `index.html`

### Requirement: A request path stays inside the web root

The server SHALL NOT let a request path leave the `http.web_root` folder, for example with `..` segments. It SHALL NOT list a folder's contents.

#### Scenario: A path tries to leave the folder

- **GIVEN** a file named `secret.txt` in the parent folder of the `http.web_root` folder
- **WHEN** a tester runs `curl -si --path-as-is http://localhost:5000/../secret.txt` and `curl -si http://localhost:5000/%2e%2e/secret.txt`
- **THEN** neither status is 200
- **AND** neither body contains the contents of `secret.txt`

### Requirement: The web shell folder is trusted and read-only to the app

The server SHALL treat the contents of the `http.web_root` folder as trusted. Whoever can write to that folder decides what the server serves.
The app image SHALL hold the web shell in `/usr/share/sidereal/web`, a folder that the app user cannot write.

#### Scenario: The app user cannot change the web shell

- **GIVEN** a running instance
- **WHEN** a tester runs `docker compose exec app sh -c 'touch /usr/share/sidereal/web/probe'`
- **THEN** the command exits with a non-zero status

### Requirement: The health probes win over web shell files

`/healthz` and `/readyz` SHALL keep their documented answers, whatever files the `http.web_root` folder holds.

#### Scenario: A file shadows a health probe

- **GIVEN** the `http.web_root` folder holds files named `healthz` and `readyz`
- **WHEN** a tester requests `GET /healthz` and `GET /readyz` on a ready server
- **THEN** the bodies are `{"status":"ok"}` and `{"status":"ready"}`

### Requirement: The server checks the web root before it connects to the database

With `http.web_root` set, the server SHALL check the folder before it connects to the database. It SHALL exit unsuccessfully when the folder is missing or holds no `index.html`.

#### Scenario: The folder is missing

- **GIVEN** an empty dedicated database
- **WHEN** Sam starts the server with `http.web_root` set to a path that does not exist
- **THEN** the process exits with a non-zero status, and its output names `http.web_root`
- **AND** the database still holds no application table

### Requirement: The app image serves the web shell and the health probes on one origin

The app image SHALL hold the server binary, the `siderealctl` binary and the built web shell, in `/usr/share/sidereal/web`. The example config file, which the image ships as its default config file, SHALL set `http.web_root` to that folder.
The browser SHALL reach the home screen and the health probes on the app's own origin. The app SHALL send no `Access-Control-Allow-Origin` header.

#### Scenario: The browser shows the server's health

- **GIVEN** a ready instance
- **WHEN** a user opens `http://localhost:5000/` in a browser
- **THEN** the page shows the text `healthy` within 5 seconds
- **AND** the browser's network log shows no request to any origin other than `http://localhost:5000`

#### Scenario: Another origin asks for the app's health

- **GIVEN** a ready instance
- **WHEN** a tester runs `curl -si -H 'Origin: http://localhost:3000' http://localhost:5000/healthz`
- **THEN** the response headers contain no `Access-Control-Allow-Origin` header

### Requirement: Only the app port is published

The `app` service SHALL publish container port 5000 on host port 5000, on the host address `SIDEREAL_HOST_BIND_ADDRESS`, which defaults to `0.0.0.0`, every host interface.
`SIDEREAL_HOST_PORT` SHALL change the host port.
`SIDEREAL_HOST_BIND_ADDRESS` SHALL change the host address, so that `127.0.0.1` publishes the port to the host alone.
The `db` service SHALL publish no host port. Only the `app` service SHALL reach the database, over the Compose network.

#### Scenario: The database has no host port

- **GIVEN** a running instance
- **WHEN** a tester runs `docker inspect --format '{{json .HostConfig.PortBindings}}'` on the `db` container
- **THEN** the output is `{}`

#### Scenario: The app listens on the default port

- **GIVEN** a running instance with `SIDEREAL_HOST_PORT` and `SIDEREAL_HOST_BIND_ADDRESS` unset
- **WHEN** a tester runs `docker compose port app 5000`
- **THEN** the output is `0.0.0.0:5000`

#### Scenario: The operator changes the host port

- **GIVEN** a `.env` file that sets `SIDEREAL_HOST_PORT=5080`
- **WHEN** Sam starts the instance and runs `curl -s http://localhost:5080/healthz`
- **THEN** the output is `{"status":"ok"}`
- **AND** nothing that the instance started listens on host port 5000

#### Scenario: The operator binds to the host alone

- **GIVEN** a `.env` file that sets `SIDEREAL_HOST_BIND_ADDRESS=127.0.0.1`
- **WHEN** a tester runs `docker compose config` and reads the `app` service's `ports`
- **THEN** the one published port has `host_ip` `127.0.0.1` and `published` `5000`

### Requirement: The app has a writable storage volume

The `app` service SHALL mount a named volume at `/var/lib/sidereal/storage` by default.
The storage bind override SHALL mount the selected host directory at that same target.
The example config file SHALL set `storage.root` to that target.
The app user SHALL be able to create, sync, and delete files there.

#### Scenario: The app user can write to storage

- **GIVEN** a running initialized instance in either supported mount mode
- **WHEN** a tester creates and deletes a probe through `docker compose exec app`
- **THEN** the command exits with status 0

#### Scenario: Storage is a named volume

- **GIVEN** a running initialized instance without a storage bind override
- **WHEN** a tester inspects the app container's mounts
- **THEN** the mount at `/var/lib/sidereal/storage` has type `volume`

### Requirement: The guide tells the operator to claim the instance first

The installation guide `docs/install.md` SHALL cover these points:

- that Sam claims the instance right after the first start, by opening the web page or by running `siderealctl reset-admin-password` first, because the claim is open to the first visitor until then, and how to keep the first start private for the terminal route: set `SIDEREAL_HOST_BIND_ADDRESS=127.0.0.1` and keep any reverse-proxy route off until the administrator exists.

#### Scenario: The guide warns about open access

- **WHEN** a reviewer reads `docs/install.md`
- **THEN** it has a section whose heading contains `Claim your instance`, and no section whose heading contains `no sign-in`
- **AND** that section names `SIDEREAL_HOST_BIND_ADDRESS=127.0.0.1`

### Requirement: The guide shows a reverse proxy with trusted proxies

The installation guide `docs/install.md` SHALL cover these points:

- how to put the instance behind a reverse proxy that terminates TLS, with a Caddy example;
- that the proxy's address, as the app sees it, must be listed in `http.trusted_proxies` in `sidereal.toml`, as a TOML array such as `trusted_proxies = ["172.18.0.1"]`, and how to find that one address for a proxy on the same machine and for one elsewhere;
- that requests carrying forwarded headers from an unlisted address are refused.

#### Scenario: The guide shows a reverse proxy

- **WHEN** a reviewer reads `docs/install.md`
- **THEN** it has a section whose heading contains `reverse proxy`, which holds a Caddyfile example and names `http.trusted_proxies`, `sidereal.toml` and `SIDEREAL_HOST_BIND_ADDRESS`
- **AND** that section does not name `SIDEREAL_TRUSTED_PROXIES`

### Requirement: The guide explains the bind address and allowed origins behind a proxy

The installation guide `docs/install.md` SHALL cover these points:

- that `SIDEREAL_HOST_BIND_ADDRESS=127.0.0.1` keeps the plain-HTTP port off the network when the proxy runs on the same machine;
- that `http.allowed_origins` in `sidereal.toml` is optional and needed only when a proxy rewrites the `Host` header.

#### Scenario: The guide explains when allowed origins are needed

- **WHEN** a reviewer reads the reverse-proxy section of `docs/install.md`
- **THEN** it says that `SIDEREAL_HOST_BIND_ADDRESS=127.0.0.1` keeps the plain-HTTP port off the network when the proxy runs on the same machine
- **AND** it names `http.allowed_origins` as optional, needed only when a proxy rewrites the `Host` header

### Requirement: The guide warns about the web root and a changed password

The installation guide `docs/install.md` SHALL cover these points:

- that a server run outside the image needs an `http.web_root` folder that only trusted users can write;
- that changing `POSTGRES_PASSWORD` after the first start does not change the database's password.

#### Scenario: The guide states the two warnings

- **WHEN** a reviewer reads `docs/install.md`
- **THEN** it says that a server run outside the image needs an `http.web_root` folder that only trusted users can write
- **AND** it says that changing `POSTGRES_PASSWORD` after the first start does not change the database's password

### Requirement: Operators can select persistent host directories independently

The repo SHALL provide `compose.storage-bind.yml` and `compose.database-bind.yml` beside `compose.yml`.
The storage override SHALL require a nonempty `SIDEREAL_HOST_STORAGE_PATH`.
The database override SHALL require a nonempty `SIDEREAL_HOST_DATABASE_PATH`.
The operator SHALL select overrides through retained `COMPOSE_FILE` configuration or equivalent explicit `-f` arguments.
Both overrides SHALL work independently and together without changing the other service's selected mount.

#### Scenario: Either directory can be chosen independently

- **WHEN** a tester resolves Compose with each override separately and then both together
- **THEN** each selected target has type `bind` and the configured source
- **AND** each unselected persistent data target (`storage` or `database`) remains a named volume

#### Scenario: An old host setting name is not read

- **GIVEN** `SIDEREAL_STORAGE_PATH` set to an existing directory and `SIDEREAL_HOST_STORAGE_PATH` unset
- **WHEN** a tester resolves Compose with the storage override
- **THEN** `docker compose config` exits unsuccessfully and names `SIDEREAL_HOST_STORAGE_PATH`

### Requirement: A bind override changes only where the data lives

Compose SHALL resolve relative host paths against its project directory.
The app SHALL receive only its container-visible storage path, without host-path forwarding.
The app SHALL retain UID/GID `10001:10001` and existing capability restrictions.

#### Scenario: A relative storage path

- **GIVEN** `SIDEREAL_HOST_STORAGE_PATH` set to a relative path
- **WHEN** a tester resolves Compose with the storage override
- **THEN** the bind source is that path resolved against the Compose project directory
- **AND** the `app` service's environment names no host path
- **AND** the `app` service keeps user `10001:10001` and its capability restrictions

### Requirement: The troubleshooting section says when to restart

The troubleshooting section SHALL explain that the app retries startup when Docker restarts it, so a database that starts late needs no action.
It SHALL tell the operator to restart with `docker compose up -d --wait` after fixing `.env`.
After an edit to `sidereal.toml`, which Compose does not treat as a change, the guide SHALL give `docker compose up -d --force-recreate --wait app`, here and wherever else it asks Sam to edit that file.

#### Scenario: The guide says how to restart

- **WHEN** a reviewer reads the troubleshooting section
- **THEN** it names `docker compose up -d --wait` as the restart after fixing `.env`
- **AND** it names `docker compose up -d --force-recreate --wait app` as the restart after editing `sidereal.toml`
- **AND** it says that a database that starts late needs no action

#### Scenario: A removed trusted proxy stops being trusted

- **GIVEN** a running Compose instance whose `sidereal.toml` sets `trusted_proxies = ["127.0.0.1"]` under `[http]`
- **AND** `GET http://127.0.0.1:5000/healthz` from inside the app container with `X-Forwarded-For: 203.0.113.9` answers 200
- **WHEN** a tester removes that item from `sidereal.toml`, runs `docker compose up -d --force-recreate --wait app`, and sends the same request again
- **THEN** the status is 400

### Requirement: The web shell answers an asset page address with index.html

With `http.web_root` set, the server SHALL answer `GET` and `HEAD` requests for
`/assets/<id>` with status 200 and the `index.html` file in the `http.web_root`
folder, where `<id>` is 36 characters: lowercase hexadecimal digits in groups
of 8, 4, 4, 4 and 12, separated by hyphens. It SHALL do so whether or not an
Asset has that id, and without a session. The answer SHALL hold no library data.

#### Scenario: The asset page address loads the web shell
- **GIVEN** a server running with `http.web_root` set to a built web shell
- **WHEN** a tester runs `curl -si http://localhost:5000/assets/0b6f3c2e-8d1a-4f7b-9c3e-2a5d6e7f8091` with no cookie
- **THEN** the status is 200
- **AND** the `Content-Type` header starts with `text/html`
- **AND** the body equals the `index.html` file in the `http.web_root` folder

#### Scenario: A HEAD request for the asset page address
- **GIVEN** a server running with `http.web_root` set to a built web shell
- **WHEN** a tester runs `curl -sI http://localhost:5000/assets/0b6f3c2e-8d1a-4f7b-9c3e-2a5d6e7f8091` with no cookie
- **THEN** the status is 200, the `Content-Type` header starts with `text/html`, and the response has no body

### Requirement: An asset page address is reserved in the web root

A file or folder in the `http.web_root` folder whose path is an asset page
address SHALL NOT be served; the address SHALL answer with `index.html`. A
request path that is not an asset page address as written, but becomes one
once its percent-encoding is decoded and its empty and `.` segments are
dropped, as the file service does, SHALL answer 404. Every other file in the
`http.web_root` folder SHALL still be served at its own path.

#### Scenario: The web shell's own files still load
- **GIVEN** a server running with `http.web_root` set to a built web shell
- **WHEN** a tester requests each script and stylesheet path that `index.html` names, with `GET` and with `HEAD`
- **THEN** each status is 200 and each `GET` body equals the file at that path in the `http.web_root` folder

#### Scenario: A file at an asset page address is not served
- **GIVEN** a server running with `http.web_root` set to a built web shell
- **AND** a tester has added a file at `assets/0b6f3c2e-8d1a-4f7b-9c3e-2a5d6e7f8091` in it
- **WHEN** a tester requests `/assets/0b6f3c2e-8d1a-4f7b-9c3e-2a5d6e7f8091`
- **THEN** the status is 200 and the body equals the `index.html` file in the `http.web_root` folder, not the added file

#### Scenario: An encoded spelling of an asset page address
- **GIVEN** a server running with `http.web_root` set to a built web shell
- **AND** a tester has added a file at `assets/0b6f3c2e-8d1a-4f7b-9c3e-2a5d6e7f8091` in it
- **WHEN** a tester runs `curl -si --path-as-is http://localhost:5000/assets/%30b6f3c2e-8d1a-4f7b-9c3e-2a5d6e7f8091`
- **THEN** the status is 404
- **AND** the body is neither the added file nor `index.html`

#### Scenario: Other paths under /assets are not asset pages
- **GIVEN** a server running with `http.web_root` set to a built web shell
- **WHEN** a tester requests `/assets/not-an-id`, `/assets/0B6F3C2E-8D1A-4F7B-9C3E-2A5D6E7F8091` and `/assets/0b6f3c2e-8d1a-4f7b-9c3e-2a5d6e7f8091/original`
- **THEN** each status is 404
- **AND** no body equals `index.html`

### Requirement: The recovery command runs inside the app container

`siderealctl` SHALL be on the app user's `PATH`, so `docker compose exec app siderealctl reset-admin-password` works. When the app container cannot start, `docker compose run --rm --no-deps app siderealctl reset-admin-password` SHALL run it in a one-off app container with the same mounts, environment and network. `docs/install.md` SHALL give that command, which asks for the password without showing it, and SHALL show `--password-stdin` only with `-T` and piped input.

#### Scenario: The recovery command is in the image

- **GIVEN** a ready instance
- **WHEN** a tester runs `docker compose exec -T app siderealctl --help`
- **THEN** the exit status is 0 and the output names `reset-admin-password`

#### Scenario: Recovery while the app is stopped

- **GIVEN** a ready instance whose database holds the current schema, and the `app` container then stopped with `docker compose stop app`
- **WHEN** a tester runs `docker compose run --rm --no-deps -T app siderealctl reset-admin-password --username sam --password-stdin` with a valid password on stdin, where `sam` is the administrator or no administrator exists
- **THEN** the exit status is 0
- **AND** `docker compose ps app` still shows no running `app` container

#### Scenario: The guide gives the command for a stopped app

- **WHEN** a reviewer reads the recovery section of `docs/install.md`
- **THEN** it gives `docker compose run --rm --no-deps app siderealctl reset-admin-password` for when the app container cannot start
- **AND** every command in it that holds `--password-stdin` also holds `-T` and reads the password from a pipe

### Requirement: The guide explains what removing the instance keeps

The installation guide `docs/install.md` SHALL cover these points:

- that `down --volumes` with one bind override deletes only the named-volume data location;
- that retained database pairing with deleted storage refuses startup;
- that an unpaired database adopts retained marker-only storage, but refuses storage containing other files;
- that permanent paired-store loss requires restoring both locations together, or deliberately removing both locations to start fresh.

#### Scenario: The guide distinguishes retained data

- **WHEN** a reviewer reads the installation guide
- **THEN** it names `.env`, the storage marker, the PostgreSQL pairing, and both persistent data locations
- **AND** it states which remain after `docker compose down --volumes`

## REMOVED Requirements

### Requirement: Compose passes the access settings to the app

**Reason**: The server no longer reads `SIDEREAL_TRUSTED_PROXIES` or `SIDEREAL_ALLOWED_ORIGINS`. Sam sets `http.trusted_proxies` and `http.allowed_origins` in `sidereal.toml`, and Compose passes no setting's value through the app's environment. The added requirement "Compose passes only the database password to the app" states what Compose passes now: one password variable per mode.

**Migration**: Move each value from `.env` into `sidereal.toml` as a TOML array, for example `SIDEREAL_TRUSTED_PROXIES=172.18.0.1` becomes `trusted_proxies = ["172.18.0.1"]` under `[http]`, then delete the old line from `.env`.

## RENAMED Requirements

- FROM: `### Requirement: A request path stays inside WEB_ROOT`
- TO: `### Requirement: A request path stays inside the web root`

- FROM: `### Requirement: The server checks WEB_ROOT before it connects to the database`
- TO: `### Requirement: The server checks the web root before it connects to the database`

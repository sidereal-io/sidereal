<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## Purpose

Says how Sam configures a Sidereal instance: one config file, `sidereal.toml`, whose values can reference environment variables or files, and which environment variables can override key by key.

## ADDED Requirements

### Requirement: The server and siderealctl read one config file

`sidereal-server` and `siderealctl` SHALL read their settings from one TOML config file. They SHALL read it from `/etc/sidereal/sidereal.toml`, or from the path that a `--config <path>` argument gives. No environment variable SHALL name the file's path. `sidereal-preview-worker` SHALL NOT read the file and SHALL NOT accept `--config`.

#### Scenario: The server reads the file that --config names
- **GIVEN** a file `/tmp/a/sidereal.toml` that sets `database.url` to a reachable test database and `http.port = 0`
- **WHEN** a tester runs `sidereal-server --config /tmp/a/sidereal.toml`
- **THEN** the server prints `sidereal-server listening on` and answers `GET /healthz` with status 200

#### Scenario: The server reads the default path without --config
- **GIVEN** an image whose `/etc/sidereal/sidereal.toml` sets a reachable `database.url`
- **WHEN** a tester runs `sidereal-server` with no arguments in that image
- **THEN** the server starts with the settings from `/etc/sidereal/sidereal.toml`

#### Scenario: An environment variable does not move the file
- **GIVEN** no file at `/etc/sidereal/sidereal.toml`, and `SIDEREAL_CONFIG=/tmp/a/sidereal.toml` in the environment, where that file is valid
- **WHEN** a tester runs `sidereal-server` with no arguments
- **THEN** it exits with a non-zero status, and stderr names `/etc/sidereal/sidereal.toml`

#### Scenario: The preview worker refuses --config
- **WHEN** a tester runs `sidereal-preview-worker --config /tmp/a/sidereal.toml`
- **THEN** it exits with a non-zero status, as for any argument it does not know

### Requirement: The server refuses arguments it does not know

`sidereal-server` SHALL accept only `--config <path>` and `--help`. `--help` SHALL print a usage text that names `--config` and exit with status 0, without reading the config file. Any other argument, or `--config` with no path, SHALL print the usage text to stderr and exit with status 2, before the server reads the config file.

#### Scenario: Help needs no config file
- **GIVEN** no file at `/etc/sidereal/sidereal.toml`
- **WHEN** a tester runs `sidereal-server --help`
- **THEN** it exits with status 0, and stdout names `--config`

#### Scenario: An unknown argument stops the server
- **WHEN** a tester runs `sidereal-server --port 5000`
- **THEN** it exits with status 2, and stderr names `--config`

#### Scenario: --config with no path stops the server
- **WHEN** a tester runs `sidereal-server --config`
- **THEN** it exits with status 2 before it reads any config file

### Requirement: A missing config file stops start-up

When the config file does not exist or cannot be read, `sidereal-server` and `siderealctl` SHALL exit with a non-zero status before they touch the database or any folder. The error SHALL name the file's path. This SHALL hold for the default path and for a path given with `--config`, and SHALL hold even when environment overrides set every setting.

#### Scenario: No file at the default path
- **GIVEN** no file at `/etc/sidereal/sidereal.toml`
- **WHEN** a tester runs `sidereal-server`
- **THEN** it exits with a non-zero status, stderr names `/etc/sidereal/sidereal.toml`, and no database connection is attempted

#### Scenario: No file at the given path
- **WHEN** a tester runs `sidereal-server --config /tmp/missing/sidereal.toml`
- **THEN** it exits with a non-zero status, and stderr names `/tmp/missing/sidereal.toml`

#### Scenario: Overrides do not replace a missing file
- **GIVEN** `SIDEREAL_DATABASE_URL` set to a reachable test database
- **WHEN** a tester runs `sidereal-server --config /tmp/missing/sidereal.toml`
- **THEN** it exits with a non-zero status, and stderr names `/tmp/missing/sidereal.toml`

#### Scenario: A file the server cannot read
- **GIVEN** a file `/tmp/a/sidereal.toml` that the server's user cannot read
- **WHEN** a tester runs `sidereal-server --config /tmp/a/sidereal.toml`
- **THEN** it exits with a non-zero status, and stderr names `/tmp/a/sidereal.toml`

### Requirement: The config file is a regular file

The config file's path SHALL name a regular file once symbolic links are followed. When it names a folder, a named pipe or a device, `sidereal-server` and `siderealctl` SHALL exit with a non-zero status without waiting on it and before they touch the database, with an error that names the path.

#### Scenario: A named pipe given as the config file
- **GIVEN** a named pipe `/tmp/a/sidereal.toml` with no writer
- **WHEN** a tester runs `sidereal-server --config /tmp/a/sidereal.toml`
- **THEN** it exits with a non-zero status within 5 seconds, and stderr names `/tmp/a/sidereal.toml`

#### Scenario: A folder given as the config file
- **GIVEN** a folder `/tmp/a/conf`
- **WHEN** a tester runs `siderealctl --config /tmp/a/conf reset-admin-password --password-stdin`
- **THEN** it exits with a non-zero status, stderr names `/tmp/a/conf`, and the command touches no database

### Requirement: The config file has three sections and eight settings

The config file SHALL hold at most the sections `http`, `database` and `storage`, and at most these settings:

- `http.port`: a whole number from 0 to 65535;
- `http.web_root`, `database.url` and `storage.root`: strings, with `storage.root` an absolute folder path;
- `http.allowed_origins` and `http.trusted_proxies`: arrays of strings;
- `database.startup_timeout_seconds` and `database.migration_timeout_seconds`: whole numbers of at least 1.

Each capability checks the values it uses.

#### Scenario: Lists are TOML arrays
- **GIVEN** a config file whose `[http]` section holds `trusted_proxies = ["172.18.0.1", "10.0.0.0/8"]`
- **WHEN** the server starts with it and a request arrives from `10.1.2.3` with `X-Forwarded-For: 203.0.113.9`
- **THEN** the server treats `10.1.2.3` as a trusted proxy

#### Scenario: A list written as one string
- **GIVEN** a config file whose `[http]` section holds `trusted_proxies = "172.18.0.1"`
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status, and stderr names `http.trusted_proxies`

### Requirement: A setting that nothing sets takes its default

When neither the config file nor its override variable sets a setting, the server SHALL use its default: `http.port` 5000; no `http.web_root`, so no web shell files are served; empty `http.allowed_origins` and `http.trusted_proxies`; 30 for each database timeout; and no `storage.root`, so the server runs without managed storage. `database.url` has no default: start-up stops. `http.port = 0` SHALL make the server listen on a free port that the system picks.

#### Scenario: A file with only database.url
- **GIVEN** a config file that holds only `[database]` with `url` set to a reachable test database
- **WHEN** a tester starts the server with it
- **THEN** the server listens on port 5000, serves no web shell files, trusts no proxy, and runs without managed storage

#### Scenario: database.url is missing
- **GIVEN** a config file that holds `[http]` with `port = 0` and no `[database]` section, and no `SIDEREAL_DATABASE_URL` in the environment
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status before touching the database, and stderr names `database.url`

### Requirement: An unknown section or key stops start-up

A section or key in the config file that is not in the list of settings SHALL stop start-up before the server touches the database or any folder. The error SHALL name the unknown section or key and SHALL NOT show its value.

#### Scenario: A misspelt key
- **GIVEN** a valid config file that also holds `trusted_proxy = ["198.51.100.77"]` in `[http]`
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status, stderr names `http.trusted_proxy`, and stderr does not contain `198.51.100.77`

#### Scenario: An unknown section
- **GIVEN** a valid config file that also holds a section `[logging]`
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status, and stderr names `logging`

### Requirement: A malformed file or a wrong type stops start-up without showing values

A config file that is not valid TOML, or a setting whose value has the wrong type, SHALL stop start-up before the server touches the database or any folder. The error SHALL name the file's path, and the setting when there is one, or the line and column when the file is not valid TOML. It SHALL NOT show any value from the file. A wrong type in the file SHALL stop start-up even when an override variable sets that setting, because types are checked on the file before overrides are applied.

#### Scenario: Invalid TOML on a line that holds a password
- **GIVEN** a config file whose line 2 is `url = "postgres://u:hunter2secret@db/sidereal` with no closing quote
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status, stderr names the file's path and line 2, and stderr does not contain `hunter2secret`

#### Scenario: A port written as a string
- **GIVEN** a config file whose `[http]` section holds `port = "5000"`
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status, and stderr names `http.port`

#### Scenario: An override does not hide a wrong type in the file
- **GIVEN** a config file whose `[http]` section holds `port = "5000"`, and `SIDEREAL_HTTP_PORT=0` in the environment
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status, and stderr names `http.port`

### Requirement: Ranges are checked on the value the server uses

A range, such as a port from 0 to 65535 or a timeout of at least 1, SHALL be checked only on the value the server will use, after overrides are applied. An out-of-range value in the file SHALL stop start-up before the server touches the database, naming the setting, unless an override variable sets that setting. An out-of-range override SHALL stop start-up, naming the variable and not its value.

#### Scenario: A timeout of zero
- **GIVEN** a config file whose `[database]` section holds `startup_timeout_seconds = 0`
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status before touching the database, and stderr names `database.startup_timeout_seconds`

#### Scenario: A valid override hides an out-of-range value in the file
- **GIVEN** a config file whose `[database]` section holds a reachable `url` and `startup_timeout_seconds = 0`, and `SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS=30` in the environment
- **WHEN** a tester starts the server with it
- **THEN** the server connects to the database and becomes ready

#### Scenario: An out-of-range override
- **GIVEN** a valid config file, and `SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS=0` in the environment
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status before touching the database, and stderr names `SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS`

### Requirement: The config file stays outside the web root

When `http.web_root` is set, the server SHALL resolve the config file's path and the web root with symbolic links followed. When the config file lies inside the web root, the server SHALL stop start-up before it touches the database, with an error that names the config file's path and `http.web_root`. The server cannot check a file that a `${file:...}` reference names, or a link or mount inside the web root, so `docs/install.md` SHALL warn about both.

#### Scenario: A config file inside the web root
- **GIVEN** a built web folder `/tmp/a/web` with `index.html`, and a config file `/tmp/a/web/sidereal.toml` that sets `web_root = "/tmp/a/web"` in `[http]` and a reachable `database.url`
- **WHEN** a tester runs `sidereal-server --config /tmp/a/web/sidereal.toml`
- **THEN** it exits with a non-zero status before touching the database, and stderr names `/tmp/a/web/sidereal.toml` and `http.web_root`

#### Scenario: A config file beside the web root
- **GIVEN** a built web folder `/tmp/a/web` with `index.html`, and a config file `/tmp/a/sidereal.toml` that sets `web_root = "/tmp/a/web"` in `[http]` and a reachable `database.url`
- **WHEN** a tester runs `sidereal-server --config /tmp/a/sidereal.toml`
- **THEN** the server starts and answers `GET /` with the web shell's `index.html`

#### Scenario: The guide warns about secret files in the web root
- **WHEN** a reviewer reads the settings section of `docs/install.md`
- **THEN** it says not to keep `sidereal.toml`, or a file that a `${file:...}` reference names, inside `http.web_root`
- **AND** it says that no symbolic link or mount may expose either kind of file inside `http.web_root`, because the server cannot see one

### Requirement: A string value can reference an environment variable

Wherever the config file holds a string, including an item of an array, `${NAME}` SHALL be replaced by the value of the environment variable `NAME` when the server starts. `NAME` SHALL start with a letter or underscore and hold only letters, digits and underscores. A variable that is present but empty SHALL give an empty string. Numbers SHALL NOT be searched for references.

#### Scenario: A password inside the database URL
- **GIVEN** a config file with `url = "postgres://sidereal:${POSTGRES_PASSWORD}@db:5432/sidereal?sslmode=disable"` in `[database]`, and `POSTGRES_PASSWORD` set to the database's password
- **WHEN** a tester starts the server with it
- **THEN** the server connects to the database and becomes ready

#### Scenario: A referenced variable is not set
- **GIVEN** the same config file and no `POSTGRES_PASSWORD` in the environment
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status before touching the database, and stderr names `POSTGRES_PASSWORD` and `database.url`

### Requirement: A string value can reference a file

Wherever the config file holds a string, `${file:<path>}` SHALL be replaced by the contents of the file at `<path>` when the server starts. `<path>` SHALL be absolute. One trailing line ending, `\n` or `\r\n`, SHALL be removed from the contents. A file that is missing, unreadable or not UTF-8 text SHALL stop start-up, with an error that names the setting and the path and does not show the file's contents.

#### Scenario: A Docker secret holds the whole URL
- **GIVEN** a file `/run/secrets/db_url` that holds a reachable database URL followed by a newline, and a config file with `url = "${file:/run/secrets/db_url}"` in `[database]`
- **WHEN** a tester starts the server with it
- **THEN** the server connects to the database and becomes ready

#### Scenario: A referenced file is missing
- **GIVEN** a config file with `url = "${file:/run/secrets/absent}"` in `[database]`
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status before touching the database, and stderr names `/run/secrets/absent` and `database.url`

#### Scenario: A relative path
- **GIVEN** a config file with `url = "${file:secrets/db_url}"` in `[database]`
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status, and stderr names `database.url`

### Requirement: A referenced file is read with bounds

The path in a `${file:<path>}` reference SHALL name a regular file once symbolic links are followed. The server SHALL refuse a folder, a named pipe or a device without waiting on it, and SHALL read at most 64 KiB and one more byte. A path that is not a regular file, or a file larger than 64 KiB, SHALL stop start-up with an error that names the setting and the path.

#### Scenario: A named pipe instead of a file
- **GIVEN** a named pipe `/tmp/a/db_url` with no writer, and a config file with `url = "${file:/tmp/a/db_url}"` in `[database]`
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status within 5 seconds, and stderr names `/tmp/a/db_url` and `database.url`

#### Scenario: A file larger than 64 KiB
- **GIVEN** a file `/tmp/a/big` of 65537 bytes, and a config file with `url = "${file:/tmp/a/big}"` in `[database]`
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status, and stderr names `/tmp/a/big` and `database.url`

### Requirement: A reference is written and escaped one way

`$${` SHALL write a literal `${`. A `$` that is not followed by `{` SHALL stand for itself. A `${` with no closing `}`, or whose name is empty or holds any other character, SHALL stop start-up with an error that names the setting. A value that a reference brings in SHALL NOT be searched for references again.

#### Scenario: An escaped reference
- **GIVEN** a config file with `web_root = "/srv/$${weird}"` in `[http]`
- **WHEN** the loader expands references, before any value check runs
- **THEN** the expanded value of `http.web_root` is the literal string `/srv/${weird}`

#### Scenario: An unterminated reference
- **GIVEN** a config file with `url = "postgres://u:${PASSWORD@db/sidereal"` in `[database]`
- **WHEN** a tester starts the server with it
- **THEN** it exits with a non-zero status, and stderr names `database.url`

#### Scenario: A referenced value that looks like a reference
- **GIVEN** a config file with `url = "postgres://u:${DB_PASSWORD}@db:5432/sidereal"`, and `DB_PASSWORD` set to `a${HOME}b`
- **WHEN** the loader expands references, before any value check runs
- **THEN** `database.url` holds `a${HOME}b` as written, not the value of `HOME`

### Requirement: An environment variable can override any setting

Each setting SHALL have one override variable: `SIDEREAL_HTTP_PORT`, `SIDEREAL_HTTP_WEB_ROOT`, `SIDEREAL_HTTP_ALLOWED_ORIGINS`, `SIDEREAL_HTTP_TRUSTED_PROXIES`, `SIDEREAL_DATABASE_URL`, `SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS`, `SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS` and `SIDEREAL_STORAGE_ROOT`. When one is present, even empty, its value SHALL replace the file's value for that setting, and the file's reference for it SHALL NOT be read. `siderealctl` SHALL apply the same overrides.

#### Scenario: The environment wins over the file
- **GIVEN** a config file with `port = 5001` in `[http]`, and `SIDEREAL_HTTP_PORT=5002` in the environment
- **WHEN** a tester starts the server with it
- **THEN** the server listens on port 5002

#### Scenario: An override supplies a setting the file leaves out
- **GIVEN** a config file with no `[database]` section, and `SIDEREAL_DATABASE_URL` set to a reachable test database
- **WHEN** a tester starts the server with it
- **THEN** the server connects to that database and becomes ready

#### Scenario: An override hides the file's reference
- **GIVEN** a config file with `url = "${file:/run/secrets/absent}"` in `[database]`, and `SIDEREAL_DATABASE_URL` set to a reachable test database
- **WHEN** a tester starts the server with it
- **THEN** the server becomes ready, and stderr does not name `/run/secrets/absent`

### Requirement: An override value is literal and checked

An override's value SHALL be used as written, with no reference expanded. An override for `http.allowed_origins` or `http.trusted_proxies` SHALL be a comma-separated list, with spaces around each item ignored and an empty value meaning an empty list. An override for a number SHALL hold decimal digits only. An invalid override SHALL stop start-up with an error that names the variable and not its value.

#### Scenario: An override list
- **GIVEN** `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1, 10.0.0.0/8` in the environment
- **WHEN** the server starts and a request arrives from `10.1.2.3` with `X-Forwarded-For: 203.0.113.9`
- **THEN** the server treats `10.1.2.3` as a trusted proxy

#### Scenario: An invalid override
- **GIVEN** `SIDEREAL_HTTP_PORT=50a0` in the environment
- **WHEN** a tester starts the server
- **THEN** it exits with a non-zero status, stderr names `SIDEREAL_HTTP_PORT`, and stderr does not contain `50a0`

### Requirement: The server says which settings came from the environment

After loading its settings, the server SHALL print one line to stderr that names every override variable it used, and SHALL NOT print their values. When it used none, it SHALL print no such line.

#### Scenario: One override used
- **GIVEN** `SIDEREAL_DATABASE_URL` set to a reachable test database, and no other override variable
- **WHEN** a tester starts the server
- **THEN** stderr holds a line that names `SIDEREAL_DATABASE_URL`, and stderr does not contain the database URL

#### Scenario: No override used
- **GIVEN** no override variable in the environment
- **WHEN** a tester starts the server with a valid config file
- **THEN** stderr names no `SIDEREAL_` variable

### Requirement: The server ignores the environment names it used to read

The server and `siderealctl` SHALL take no setting from any environment variable other than the eight override variables and the variables the config file references. In particular they SHALL NOT read `DATABASE_URL`, `DATABASE_STARTUP_TIMEOUT_SECONDS`, `DATABASE_MIGRATION_TIMEOUT_SECONDS`, `WEB_ROOT`, `STORAGE_ROOT`, `PORT`, `SIDEREAL_TRUSTED_PROXIES` or `SIDEREAL_ALLOWED_ORIGINS`, unless the file references one. Names that other software owns keep their meaning.

#### Scenario: A stale DATABASE_URL is ignored
- **GIVEN** a config file whose `database.url` names reachable database A, and `DATABASE_URL` in the environment naming database B
- **WHEN** a tester starts the server with it
- **THEN** the server applies its migrations to database A, and database B is unchanged

#### Scenario: A stale trusted-proxy variable is ignored
- **GIVEN** a valid config file with no `trusted_proxies`, and `SIDEREAL_TRUSTED_PROXIES=127.0.0.1` in the environment
- **WHEN** a caller at `127.0.0.1` sends `GET /healthz` with `X-Forwarded-For: 203.0.113.9`
- **THEN** the status is 400

#### Scenario: A host setting does not reach the server
- **GIVEN** a valid config file, and `SIDEREAL_HOST_PORT=5080` in the environment
- **WHEN** a tester starts the server with it
- **THEN** the server starts normally and prints no error about `SIDEREAL_HOST_PORT`

### Requirement: Host settings belong to Compose only

The Compose files SHALL read the host settings `SIDEREAL_HOST_PORT`, `SIDEREAL_HOST_BIND_ADDRESS`, `SIDEREAL_HOST_STORAGE_PATH`, `SIDEREAL_HOST_DATABASE_PATH` and `SIDEREAL_HOST_DATABASE_TLS_PATH` from `.env`. Compose SHALL NOT pass any host setting into the app container.

#### Scenario: No host setting in the container
- **GIVEN** a `.env` file that sets `SIDEREAL_HOST_PORT=5080` and `SIDEREAL_HOST_BIND_ADDRESS=127.0.0.1`
- **WHEN** a reviewer runs `docker compose config --format json`
- **THEN** the `app` service's `environment` holds no name that starts with `SIDEREAL_HOST_`

### Requirement: Names owned by other software keep their meaning

`PGSSLROOTCERT`, `PGSSLCERT` and `PGSSLKEY` SHALL stay inputs that the database client reads itself. `POSTGRES_PASSWORD` in `.env` SHALL stay the bundled database's password, which PostgreSQL reads on its first start. The `COMPOSE_*` names SHALL stay Compose's own.

#### Scenario: A certificate path from PGSSLROOTCERT
- **GIVEN** a config file whose `database.url` uses `sslmode=verify-full` with no `sslrootcert`, and `PGSSLROOTCERT` naming a readable CA certificate for the database
- **WHEN** a tester starts the server with it
- **THEN** the server verifies the database's certificate against that CA

### Requirement: The settings are documented in one place

`docs/install.md` SHALL list every setting with its section, key, type, default and override variable, give an example of `${VAR}` and of `${file:/path}`, and say that an override variable wins over the config file. `sidereal.example.toml` SHALL name every setting: it SHALL set `http.web_root`, `storage.root` and `database.url`, and show the other five in comments.

#### Scenario: Each setting is documented
- **WHEN** a reviewer searches `docs/install.md` for each of the eight settings and each of the eight override variables
- **THEN** every one is found

#### Scenario: The example file names every setting
- **WHEN** a reviewer searches `sidereal.example.toml` for `port`, `web_root`, `allowed_origins`, `trusted_proxies`, `url`, `startup_timeout_seconds`, `migration_timeout_seconds` and `root`
- **THEN** every one is found, as a setting or a commented-out example
- **AND** `web_root`, `root` and `url` are set, and the other five appear only in comments

### Requirement: The contributor guide says how to move an instance to the config file

`CONTRIBUTING.md` SHALL give the steps that move an existing instance from environment settings to `sidereal.toml`. The steps SHALL find the old names in shell exports and launch scripts as well as in `.env`, move or rename each one, check the published address and port before the first start, and keep a private copy of the old `.env` for a rollback. They SHALL map each of the eight old server names to its key in `sidereal.toml`, for a server run with or without Compose.

#### Scenario: The steps cover settings outside .env
- **WHEN** a reviewer reads the migration steps in `CONTRIBUTING.md`
- **THEN** they say to look for the old names in shell exports and launch scripts as well as in `.env`
- **AND** they say to run `docker compose config` and check the `app` service's published address and port before the first start
- **AND** they say that a rollback restores the copy of the old `.env`

#### Scenario: The steps map every old server name
- **WHEN** a reviewer reads the migration steps in `CONTRIBUTING.md`
- **THEN** they name the key in `sidereal.toml` for each of `PORT`, `WEB_ROOT`, `STORAGE_ROOT`, `DATABASE_URL`, `DATABASE_STARTUP_TIMEOUT_SECONDS`, `DATABASE_MIGRATION_TIMEOUT_SECONDS`, `SIDEREAL_TRUSTED_PROXIES` and `SIDEREAL_ALLOWED_ORIGINS`
- **AND** they say how a server run without Compose is given the file, with `--config <path>` or the default `/etc/sidereal/sidereal.toml`
- **AND** they say that such a server does not read `.env`, and gets its password from a `${file:...}` reference or its process manager's environment

#### Scenario: The steps keep the copy of .env private
- **WHEN** a reviewer reads the migration steps in `CONTRIBUTING.md`
- **THEN** they run `chmod 600 .env` before copying it, and copy it with `cp -p`, so the copy is readable only by its owner

<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## MODIFIED Requirements

### Requirement: Explicit database configuration

The server SHALL require `database.url` for a dedicated PostgreSQL 18 database. It SHALL reject missing, malformed, or unsupported configuration before database writes.
Errors SHALL identify the failure category without exposing credentials, connection strings, or raw database errors.

#### Scenario: Missing configuration
- **WHEN** Sam starts the server with a config file that has no `database.url`
- **THEN** the process exits unsuccessfully and reports missing database configuration, naming `database.url`

#### Scenario: Unsupported PostgreSQL
- **WHEN** Sam connects to PostgreSQL with a major version other than 18
- **THEN** startup fails and leaves database objects and rows unchanged

#### Scenario: Secret-bearing failures
- **WHEN** connection parsing or authentication fails with a distinctive password in the configuration
- **THEN** captured stdout and stderr contain neither that password nor the connection string

### Requirement: Database deadlines are configurable and bounded

The server SHALL exit unsuccessfully when startup exceeds its configured connection deadline, defaulting to 30 seconds.
`database.startup_timeout_seconds` and `database.migration_timeout_seconds` SHALL accept a positive whole number of seconds and default to 30.
Invalid timeout values SHALL fail before connecting.

#### Scenario: Unavailable database
- **WHEN** the configured database refuses connections or never responds
- **THEN** startup fails by the configured connection deadline, allowing 250 milliseconds of scheduling tolerance

### Requirement: Connection failures name their cause

When startup cannot open its database connection, the server SHALL report which of these causes applies:

- **unreachable**: the host name does not resolve, the connection is refused or reset, the host does not answer before the connection deadline, or PostgreSQL reports that it is starting up or shutting down;
- **login rejected**: PostgreSQL rejects the user, the password, or the client's address;

#### Scenario: PostgreSQL is not running

- **WHEN** Sam starts the server with `database.url` naming a loopback port where nothing listens
- **THEN** the process exits unsuccessfully
- **AND** a line of its stderr starts with `database unreachable`

#### Scenario: The host name does not resolve

- **WHEN** Sam starts the server with a `database.url` host under the `.invalid` domain
- **THEN** the process exits unsuccessfully and a line of its stderr starts with `database unreachable`

#### Scenario: The host never answers

- **WHEN** Sam starts the server against a listener that accepts TCP connections but never replies, with a 1-second startup deadline
- **THEN** the process exits unsuccessfully within 1.25 seconds and a line of its stderr starts with `database unreachable`

#### Scenario: An override and an unreachable database

- **GIVEN** `SIDEREAL_DATABASE_URL` set to a URL naming a loopback port where nothing listens, and a valid config file
- **WHEN** Sam starts the server
- **THEN** the process exits unsuccessfully
- **AND** a line of its stderr names `SIDEREAL_DATABASE_URL` as an override, and a later line starts with `database unreachable`
- **AND** stderr does not contain the URL

### Requirement: Certificate files are checked before connecting

Before it connects, startup SHALL read every certificate or key file that the configuration names.
That includes `sslrootcert`, `sslcert`, and `sslkey` in `database.url`, and the `PGSSLROOTCERT`, `PGSSLCERT`, and `PGSSLKEY` environment variables.
A certificate given inline as PEM text needs no file.
When a named file is missing, cannot be read, is not a regular file, or is too large, startup SHALL fail without opening a database connection.

#### Scenario: The CA path cannot be read

- **WHEN** Sam starts the server with `sslrootcert` naming a directory
- **THEN** the process exits unsuccessfully and a line of its stderr starts with `database TLS certificate file unreadable`

<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## MODIFIED Requirements

### Requirement: Explicit database configuration

The server SHALL require `database.url` for a dedicated PostgreSQL 18 database. It SHALL reject missing, malformed, or unsupported configuration before database writes.
Errors SHALL identify the failure category without exposing credentials, connection strings, or raw database errors.

#### Scenario: Missing configuration
- **WHEN** Sam starts the server with a config file that has no `database.url`, and no `SIDEREAL_DATABASE_URL` in the environment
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

### Requirement: A TLS or missing-database failure names its cause

When startup cannot open its database connection, the server SHALL report which of these causes applies:

- **TLS failed**: certificate or hostname verification fails in a verified `sslmode`, including a failure reported during the TLS handshake;
- **database missing**: the server accepts the login but the configured database does not exist.

A verified TLS mode with a trusted certificate SHALL still start.

#### Scenario: The certificate does not verify

- **WHEN** the database presents an untrusted certificate, or a certificate for another host, with `sslmode=verify-full`
- **THEN** startup fails and a line of its stderr starts with `database TLS verification failed`
- **AND** database objects and rows remain unchanged

#### Scenario: The database name is wrong

- **WHEN** Sam starts the server with valid credentials and a database name that does not exist
- **THEN** the process exits unsuccessfully and a line of its stderr starts with `database does not exist`

#### Scenario: A trusted CA certificate verifies

- **WHEN** Sam starts the server with `sslmode=verify-ca` and `sslrootcert` naming the CA that signed the database's certificate
- **THEN** startup succeeds and `/readyz` returns `200 {"status":"ready"}`

### Requirement: Each connection failure message starts with a fixed phrase

Each connection failure message SHALL start with a fixed phrase for its cause and SHALL name one recovery action.
The fixed phrases SHALL be `database unreachable`, `database login rejected`, `database TLS verification failed`, and `database does not exist`.
A connection failure that matches none of these causes SHALL keep the existing `database connection failed` message.
A deadline that expires after the connection opens SHALL keep the existing `database startup deadline exceeded` message.

#### Scenario: The deadline expires after the connection opens

- **WHEN** another session holds an exclusive lock on the migration table and Sam starts the server with a 1-second startup deadline
- **THEN** the process exits unsuccessfully and a line of its stderr starts with `database startup deadline exceeded`

### Requirement: A connection lost during startup checks is unreachable

A connection lost while startup checks ownership or migration history SHALL be reported as unreachable, not as an ownership or history fault. That includes a session that PostgreSQL ends because it is shutting down.

#### Scenario: PostgreSQL ends the session during startup

- **WHEN** startup is reading migration history and PostgreSQL ends its session with SQLSTATE `57P01`
- **THEN** the process exits unsuccessfully and a line of its stderr starts with `database unreachable`

### Requirement: Connection failure messages stay redacted

Every connection failure message SHALL keep the existing redaction: no password, user name, connection string, certificate detail, or raw database error.
A failed connection SHALL leave database objects and rows unchanged.

#### Scenario: The password is wrong

- **WHEN** Sam starts the server with a distinctive wrong password for an existing role
- **THEN** the process exits unsuccessfully and a line of its stderr starts with `database login rejected`
- **AND** stderr contains neither that password nor the connection string

#### Scenario: An override sets a URL with a wrong password

- **GIVEN** a config file whose `database.url` names a reachable database, and `SIDEREAL_DATABASE_URL` set to the same URL with a distinctive wrong password
- **WHEN** Sam starts the server
- **THEN** the process exits unsuccessfully
- **AND** a line of its stderr names `SIDEREAL_DATABASE_URL` as an override, and a later line starts with `database login rejected`
- **AND** stderr contains neither that password nor either URL

### Requirement: Only a small regular file passes the certificate check

The certificate file check SHALL accept only regular files of at most 1 MiB, and it SHALL NOT wait on a file that never finishes reading.

#### Scenario: The CA path is a named pipe

- **WHEN** Sam starts the server with `sslrootcert` naming a named pipe that nothing writes to
- **THEN** the process exits unsuccessfully within 1 second and a line of its stderr starts with `database TLS certificate file unreadable`

### Requirement: An unreadable certificate file has one redacted message

The message for an unreadable certificate file SHALL start with `database TLS certificate file unreadable` and SHALL tell Sam to check the certificate paths in the configuration.
The message SHALL NOT contain the path or any file content.

#### Scenario: The CA file is missing

- **WHEN** Sam starts the server with `sslmode=verify-full` and `sslrootcert` naming a file that does not exist
- **THEN** the process exits unsuccessfully and a line of its stderr starts with `database TLS certificate file unreadable`
- **AND** stderr does not contain the configured path

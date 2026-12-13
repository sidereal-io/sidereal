## MODIFIED Requirements

### Requirement: Explicit database configuration

The server SHALL require `SIDEREAL_DATABASE_URL` for a dedicated PostgreSQL 18 database. It SHALL reject missing, malformed, or unsupported configuration before database writes.
Errors SHALL identify the failure category without exposing credentials, connection strings, or raw database errors.

#### Scenario: Missing configuration
- **WHEN** Sam starts the server without `SIDEREAL_DATABASE_URL`
- **THEN** the process exits unsuccessfully and reports missing database configuration

#### Scenario: Unsupported PostgreSQL
- **WHEN** Sam connects to PostgreSQL with a major version other than 18
- **THEN** startup fails and leaves database objects and rows unchanged

#### Scenario: Secret-bearing failures
- **WHEN** connection parsing or authentication fails with a distinctive password in the configuration
- **THEN** captured stdout and stderr contain neither that password nor the connection string

### Requirement: Database deadlines are configurable and bounded

The server SHALL exit unsuccessfully when startup exceeds its configured connection deadline, defaulting to 30 seconds.
`SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS` and `SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS` SHALL accept positive seconds and default to 30.
Invalid timeout values SHALL fail before connecting.

#### Scenario: Unavailable database
- **WHEN** the configured database refuses connections or never responds
- **THEN** startup fails by the configured connection deadline, allowing 250 milliseconds of scheduling tolerance

### Requirement: Connection failures name their cause

When startup cannot open its database connection, the server SHALL report which of these causes applies:

- **unreachable**: the host name does not resolve, the connection is refused or reset, the host does not answer before the connection deadline, or PostgreSQL reports that it is starting up or shutting down;
- **login rejected**: PostgreSQL rejects the user, the password, or the client's address;

#### Scenario: PostgreSQL is not running

- **WHEN** Sam starts the server with `SIDEREAL_DATABASE_URL` naming a loopback port where nothing listens
- **THEN** the process exits unsuccessfully
- **AND** its output starts with `database unreachable`

#### Scenario: The host name does not resolve

- **WHEN** Sam starts the server with a `SIDEREAL_DATABASE_URL` host under the `.invalid` domain
- **THEN** the process exits unsuccessfully and its output starts with `database unreachable`

#### Scenario: The host never answers

- **WHEN** Sam starts the server against a listener that accepts TCP connections but never replies, with a 1-second startup deadline
- **THEN** the process exits unsuccessfully within 1.25 seconds and its output starts with `database unreachable`

### Requirement: Certificate files are checked before connecting

Before it connects, startup SHALL read every certificate or key file that the configuration names.
That includes `sslrootcert`, `sslcert`, and `sslkey` in `SIDEREAL_DATABASE_URL`, and the `PGSSLROOTCERT`, `PGSSLCERT`, and `PGSSLKEY` environment variables.
A certificate given inline as PEM text needs no file.
When a named file is missing, cannot be read, is not a regular file, or is too large, startup SHALL fail without opening a database connection.

#### Scenario: The CA path cannot be read

- **WHEN** Sam starts the server with `sslrootcert` naming a directory
- **THEN** the process exits unsuccessfully and its output starts with `database TLS certificate file unreadable`

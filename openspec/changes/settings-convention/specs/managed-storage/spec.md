## MODIFIED Requirements

### Requirement: Storage configuration is explicit

The server SHALL accept `SIDEREAL_STORAGE_ROOT` as an absolute path to an existing directory.
An explicitly empty or relative setting SHALL fail before database writes.
An unset setting SHALL preserve direct database-only health serving.
The server SHALL NOT create the storage root directory.

#### Scenario: Direct database-only operation

- **WHEN** a tester starts the server with valid database configuration and no `SIDEREAL_STORAGE_ROOT`
- **THEN** the server reaches readiness without accessing a managed storage directory

#### Scenario: Invalid storage configuration

- **WHEN** `SIDEREAL_STORAGE_ROOT` is empty, relative, absent from disk, or a regular file
- **THEN** startup exits unsuccessfully before database writes and creates no storage directory

### Requirement: Ingest uses the storage root that passed pairing

Startup SHALL resolve `SIDEREAL_STORAGE_ROOT` once, with symbolic links followed,
whether or not `SIDEREAL_HTTP_WEB_ROOT` is set. Pairing, the web-root overlap check and the
object store SHALL all use that resolved folder. The object store SHALL open
the resolved folder once and keep that open folder for every ingest and
original read. Before it accepts work, it SHALL read the marker through that
open folder and refuse to start when the marker's UUID differs from the UUID
the database paired with.

#### Scenario: Storage root is a symbolic link
- **WHEN** `SIDEREAL_STORAGE_ROOT` is a symbolic link to a valid folder and `SIDEREAL_HTTP_WEB_ROOT` is unset
- **THEN** the server starts, pairs that folder, and accepts an upload whose object appears under the link's target
- **AND** after a restart with the same settings, the pairing UUID is unchanged and the uploaded original is still returned

#### Scenario: Root replaced after pairing
- **WHEN** the folder at `SIDEREAL_STORAGE_ROOT` is replaced by another folder with a different marker after pairing succeeds and before the object store starts
- **THEN** startup fails before serving HTTP, with a message that names `SIDEREAL_STORAGE_ROOT`
- **AND** neither folder gains `tmp`, `store` or any object

### Requirement: Managed storage stays outside the web root

When both `SIDEREAL_STORAGE_ROOT` and `SIDEREAL_HTTP_WEB_ROOT` are set, startup SHALL resolve both
paths with symbolic links followed. It SHALL refuse to start when they are the
same folder or one holds the other. It SHALL refuse before any database write
and before serving HTTP, with a message that names `SIDEREAL_STORAGE_ROOT` and
`SIDEREAL_HTTP_WEB_ROOT`.

#### Scenario: Storage inside the web root
- **WHEN** `SIDEREAL_STORAGE_ROOT` is a folder inside `SIDEREAL_HTTP_WEB_ROOT`
- **THEN** startup exits unsuccessfully before database writes, and its message names `SIDEREAL_STORAGE_ROOT` and `SIDEREAL_HTTP_WEB_ROOT`

#### Scenario: Web root inside storage
- **WHEN** `SIDEREAL_HTTP_WEB_ROOT` is a folder inside `SIDEREAL_STORAGE_ROOT`
- **THEN** startup exits unsuccessfully before database writes, and its message names `SIDEREAL_STORAGE_ROOT` and `SIDEREAL_HTTP_WEB_ROOT`

#### Scenario: Same folder through a symbolic link
- **WHEN** `SIDEREAL_STORAGE_ROOT` is a symbolic link that resolves to `SIDEREAL_HTTP_WEB_ROOT`
- **THEN** startup exits unsuccessfully before database writes, and its message names `SIDEREAL_STORAGE_ROOT` and `SIDEREAL_HTTP_WEB_ROOT`

#### Scenario: Separate folders
- **WHEN** `SIDEREAL_STORAGE_ROOT` and `SIDEREAL_HTTP_WEB_ROOT` resolve to folders where neither holds the other
- **THEN** startup continues to storage pairing as before

### Requirement: The server serves the web root it checked

Startup SHALL resolve `SIDEREAL_HTTP_WEB_ROOT` once, with symbolic links followed. The
overlap check, the `index.html` check and the web-file fallback SHALL all use
that resolved folder, not the configured path. A `SIDEREAL_HTTP_WEB_ROOT` symbolic link
repointed after startup SHALL change nothing that is served until the server
restarts.

#### Scenario: Web root link repointed after startup
- **GIVEN** `SIDEREAL_HTTP_WEB_ROOT` is a symbolic link to a built web folder, and the server has started with a separate `SIDEREAL_STORAGE_ROOT`
- **WHEN** the link is repointed at the folder that holds `SIDEREAL_STORAGE_ROOT`, and a caller with no session requests a stored object's path through the web-file fallback
- **THEN** the response contains no bytes of the object
- **AND** `GET /` still returns the `index.html` of the folder the link named at startup

### Requirement: The installation guide covers what the overlap check cannot see

The startup overlap check compares resolved paths only. A symbolic link
created inside `SIDEREAL_HTTP_WEB_ROOT`, and a bind mount or other mount that exposes the
storage folder inside `SIDEREAL_HTTP_WEB_ROOT`, are outside it. The installation guide SHALL
state that the two folders must not overlap, and that no mount or link may
expose `SIDEREAL_STORAGE_ROOT` inside `SIDEREAL_HTTP_WEB_ROOT`. It SHALL also say that the server
resolves `SIDEREAL_HTTP_WEB_ROOT` at startup, so a repointed `SIDEREAL_HTTP_WEB_ROOT` link takes effect
only after a restart.

#### Scenario: The installation guide warns about mounts and links
- **WHEN** a reviewer reads the section of `docs/install.md` on running the server outside the image
- **THEN** it says that `SIDEREAL_STORAGE_ROOT` and `SIDEREAL_HTTP_WEB_ROOT` must not overlap
- **AND** it says that no mount or symbolic link may expose `SIDEREAL_STORAGE_ROOT` inside `SIDEREAL_HTTP_WEB_ROOT`
- **AND** it says that a repointed `SIDEREAL_HTTP_WEB_ROOT` link takes effect only after the server restarts

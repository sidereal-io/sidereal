<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## MODIFIED Requirements

### Requirement: Storage configuration is explicit

The server SHALL accept `storage.root` as an absolute path to an existing directory.
An explicitly empty or relative setting SHALL fail before database writes.
When neither the config file nor its override variable `SIDEREAL_STORAGE_ROOT` sets `storage.root`, the server SHALL preserve direct database-only health serving.
The server SHALL NOT create the storage root directory.

#### Scenario: Direct database-only operation

- **WHEN** a tester starts the server with valid database configuration and no `storage.root`
- **THEN** the server reaches readiness without accessing a managed storage directory

#### Scenario: Invalid storage configuration

- **WHEN** `storage.root` is empty, relative, absent from disk, or a regular file
- **THEN** startup exits unsuccessfully before database writes and creates no storage directory

### Requirement: Ingest uses the storage root that passed pairing

Startup SHALL resolve `storage.root` once, with symbolic links followed,
whether or not `http.web_root` is set. Pairing, the web-root overlap check and the
object store SHALL all use that resolved folder. The object store SHALL open
the resolved folder once and keep that open folder for every ingest and
original read. Before it accepts work, it SHALL read the marker through that
open folder and refuse to start when the marker's UUID differs from the UUID
the database paired with.

#### Scenario: Storage root is a symbolic link
- **WHEN** `storage.root` is a symbolic link to a valid folder and `http.web_root` is not set
- **THEN** the server starts, pairs that folder, and accepts an upload whose object appears under the link's target
- **AND** after a restart with the same settings, the pairing UUID is unchanged and the uploaded original is still returned

#### Scenario: Root replaced after pairing
- **WHEN** the folder at `storage.root` is replaced by another folder with a different marker after pairing succeeds and before the object store starts
- **THEN** startup fails before serving HTTP, with a message that names `storage.root`
- **AND** neither folder gains `tmp`, `store` or any object

### Requirement: Managed storage stays outside the web root

When both `storage.root` and `http.web_root` are set, startup SHALL resolve both
paths with symbolic links followed. It SHALL refuse to start when they are the
same folder or one holds the other. It SHALL refuse before any database write
and before serving HTTP, with a message that names `storage.root` and
`http.web_root`.

#### Scenario: Storage inside the web root
- **WHEN** `storage.root` is a folder inside `http.web_root`
- **THEN** startup exits unsuccessfully before database writes, and its message names `storage.root` and `http.web_root`

#### Scenario: Web root inside storage
- **WHEN** `http.web_root` is a folder inside `storage.root`
- **THEN** startup exits unsuccessfully before database writes, and its message names `storage.root` and `http.web_root`

#### Scenario: Same folder through a symbolic link
- **WHEN** `storage.root` is a symbolic link that resolves to `http.web_root`
- **THEN** startup exits unsuccessfully before database writes, and its message names `storage.root` and `http.web_root`

#### Scenario: Separate folders
- **WHEN** `storage.root` and `http.web_root` resolve to folders where neither holds the other
- **THEN** startup continues to storage pairing as before

### Requirement: The server serves the web root it checked

Startup SHALL resolve `http.web_root` once, with symbolic links followed. The
overlap check, the `index.html` check and the web-file fallback SHALL all use
that resolved folder, not the configured path. An `http.web_root` symbolic link
repointed after startup SHALL change nothing that is served until the server
restarts.

#### Scenario: Web root link repointed after startup
- **GIVEN** `http.web_root` is a symbolic link to a built web folder, and the server has started with a separate `storage.root`
- **WHEN** the link is repointed at the folder that holds `storage.root`, and a caller with no session requests a stored object's path through the web-file fallback
- **THEN** the response contains no bytes of the object
- **AND** `GET /` still returns the `index.html` of the folder the link named at startup

### Requirement: The installation guide covers what the overlap check cannot see

The startup overlap check compares resolved paths only. A symbolic link
created inside `http.web_root`, and a bind mount or other mount that exposes the
storage folder inside `http.web_root`, are outside it. The installation guide SHALL
state that the two folders must not overlap, and that no mount or link may
expose `storage.root` inside `http.web_root`. It SHALL also say that the server
resolves `http.web_root` at startup, so a repointed `http.web_root` link takes effect
only after a restart.

#### Scenario: The installation guide warns about mounts and links
- **WHEN** a reviewer reads the section of `docs/install.md` on running the server outside the image
- **THEN** it says that `storage.root` and `http.web_root` must not overlap
- **AND** it says that no mount or symbolic link may expose `storage.root` inside `http.web_root`
- **AND** it says that a repointed `http.web_root` link takes effect only after the server restarts

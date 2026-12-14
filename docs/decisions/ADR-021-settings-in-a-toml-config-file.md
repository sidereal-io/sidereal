---
id: adrs-adr021
date: 2026-12-13
status: accepted
title: 'ADR-021: Settings in a TOML Config File'
description: Architecture decision record for reading Sidereal's settings from one TOML file, with references to environment variables and files, and key-by-key environment overrides.
---

# ADR-021: Settings in a TOML Config File

## Context

The server and its operator command, `siderealctl`, need eight settings: the listening port, the web shell folder, the allowed origins, the trusted proxies, the database URL, two database timeouts and the managed-storage folder. Before this decision each one was an environment variable, under mixed names. The database URL carried the database password, so the password showed in `docker inspect`, in `/proc/<pid>/environ` and in every child process's environment. Lists were comma-separated strings. A systemd install expects a file. Once an instance ships, every install's configuration follows whatever we choose, so changing the model later means every operator rewrites theirs.

## Decision

Sidereal reads its settings from one TOML config file, `sidereal.toml`, at `/etc/sidereal/sidereal.toml` or at the path a `--config` argument gives. The file has the sections `http`, `database` and `storage`, and an unknown section or key stops start-up. A string value can reference an environment variable as `${NAME}` or a file as `${file:/path}`, so a secret such as a password can live in an environment variable or a Docker secret instead of in the file. Each setting can also be overridden by one environment variable, `SIDEREAL_<SECTION>_<KEY>`, which wins over the file.

## Consequences

Easier:

- A secret reaches the server through a reference, so the file can be shared or committed to a private repository without the password, and Compose no longer puts the whole database URL in the container's environment.
- Lists are TOML arrays, and numbers are typed, so the server can name a wrong value's key precisely.
- A typo in a key name stops start-up instead of being ignored. This matters most for `http.trusted_proxies`, a trust setting.
- A systemd unit, a test or a container can change one setting with one environment variable, without editing the file.

Harder:

- The file is not the whole truth: an override variable silently beats it. The server prints the names of the override variables it used at start, so the operator can see which settings came from the environment.
- A misspelt override variable is ignored, because refusing unknown `SIDEREAL_*` names would stop servers whose shells hold Compose's own `SIDEREAL_HOST_*` settings.
- Every install needs a file, even a test run. The tests and dev scripts write one.
- The server has a parser and a reference syntax to keep correct, including never showing a value in an error.
- Adding a setting means adding a key, a type, a default and an override name together.

## Alternatives Considered

### Alternative 1: Keep environment variables only

- **Pros**: Nothing to parse. Works the same in every process manager.
- **Cons**: Secrets stay visible in the process environment. Lists stay comma-separated strings. A misspelt variable is ignored.
- **Why not**: The database password is exposed wherever the environment is, and the trust setting `trusted_proxies` cannot be checked for typos.

### Alternative 2: A file with no environment overrides

- **Pros**: The file is the whole truth; nothing else can change a setting.
- **Cons**: A systemd unit or a test must write or edit a file to change one setting.
- **Why not**: A deployment where one value differs per host, or a test that changes one value, would have to template the whole file. Setting any key from the environment, as Backstage's `APP_CONFIG_*` allows, avoids that.

### Alternative 3: A configuration library that merges files and environment, such as figment or config-rs

- **Pros**: Merging, overrides and many formats for free.
- **Cons**: Each brings its own environment naming and precedence rules, and its error text quotes the offending value, which may be a password.
- **Why not**: Sidereal must never show a setting's value in an error, and it needs only eight keys; a small loader of its own is easier to keep to that rule.

### Alternative 4: References as TOML tables, such as `{ file = "/run/secrets/db" }`

- **Pros**: Explicit; needs no escaping rule.
- **Cons**: A table replaces a whole value, so it cannot put a password inside a URL.
- **Why not**: The bundled install builds its database URL around a password from `.env`, which needs a reference inside a string.

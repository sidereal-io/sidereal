---
id: adrs-adr021
date: 2026-12-13
status: accepted
title: 'ADR-021: Setting Names Follow One Section Scheme'
description: Architecture decision record for naming every Sidereal setting SIDEREAL_<SECTION>_<NAME>, read from the environment now and mappable one-to-one to a later config file.
---

# ADR-021: Setting Names Follow One Section Scheme

## Context

A self-hosted Sidereal instance is configured through environment variables, which Docker Compose fills from a `.env` file. Before this decision the server read names in three styles: unprefixed (`DATABASE_URL`, `PORT`), prefixed and flat (`SIDEREAL_TRUSTED_PROXIES`), and Compose-only host names that shared the server's prefix but never reached the server (`SIDEREAL_PORT`). Each new setting would have added a fourth style. Once a release ships, every rename breaks every install, so the scheme has to be fixed before then. A config file may be wanted later, and its keys must not force a second rename.

## Decision

Every setting the server reads is named `SIDEREAL_<SECTION>_<NAME>`, with single underscores, and comes from the environment only. `<SECTION>` comes from a closed list of one-word sections, today `HTTP`, `DATABASE` and `STORAGE`. So the first word after `SIDEREAL_` is always the section, and the rest, lower-cased, is the key: `SIDEREAL_HTTP_TRUSTED_PROXIES` is `http.trusted_proxies`.

A later config file is allowed if each of its keys maps one-to-one to an environment name by that rule. The section `HOST` is reserved for host settings that only Compose reads, such as `SIDEREAL_HOST_PORT`. The server never reads a `SIDEREAL_HOST_` name.

Names that other software owns keep their names: `POSTGRES_PASSWORD` (the Postgres image), `COMPOSE_FILE` and `COMPOSE_PROJECT_NAME` (Docker Compose), and `PGSSLROOTCERT`, `PGSSLCERT` and `PGSSLKEY` (the PostgreSQL client library). Developer and test variables are not settings. They may use the `SIDEREAL_` prefix, but never followed by a section word or `HOST_`.

## Consequences

- Sam can read any setting as a section and a key, and can tell a host setting from a server setting by its name alone.
- A config file can be added without renaming anything: each key is derived from an existing environment name, and the environment can keep overriding the file.
- Adding a section is a deliberate act. It must be one word, and it needs a code change and a documentation change, because the section list is closed.
- Names are longer than before, for example `SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS`.
- Every install that existed before this decision has to rename its settings once. The server refuses to start while an old name has a nonempty value, and names its replacement. Compose passes the old host names and `DATABASE_URL` to the server as markers, so an old name in `.env` stops the instance too. An old name set to an empty value is ignored, as it changed nothing before.

## Alternatives Considered

### Alternative 1: Double underscore between section and name
- **Pros**: `SIDEREAL_HTTP__TRUSTED_PROXIES` splits without a section list, and config libraries such as `figment` understand it out of the box. A new section needs no code change.
- **Cons**: the double underscore is easy to mistype and hard to see in a `.env` file.
- **Why not**: Sam types these names by hand. A single underscore reads naturally, and the closed section list already removes the ambiguity a single underscore would otherwise cause.

### Alternative 2: Environment only, with a config file ruled out
- **Pros**: one source of settings, and no mapping rule to keep exact.
- **Cons**: a config file later would need a new decision and could pick keys that disagree with the environment names.
- **Why not**: allowing a later file on a one-to-one mapping costs nothing now and protects installs from a second rename.

### Alternative 3: Keep the Compose host names in the shared prefix without a section
- **Pros**: no rename for `SIDEREAL_PORT`, `SIDEREAL_STORAGE_PATH` and the rest.
- **Cons**: `SIDEREAL_DATABASE_PATH` would read as a server setting `database.path`, which the server does not have.
- **Why not**: the scheme only helps if every name parses the same way, so the host names need a section of their own.

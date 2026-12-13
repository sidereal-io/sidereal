<!-- Plain language: Write questions and answers so a reader without the conversation can understand each decision and its source. Keep the confirmation marker exactly as written. -->

## Story

#473 settings-convention — every Sidereal setting follows one naming scheme before main's first release.
https://github.com/sidereal-io/sidereal/issues/473

## Decisions

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | Which settings does the server read today, under which names? | Eight: `PORT` (`main.rs`), `WEB_ROOT`, `STORAGE_ROOT`, `DATABASE_URL`, `DATABASE_STARTUP_TIMEOUT_SECONDS`, `DATABASE_MIGRATION_TIMEOUT_SECONDS`, `SIDEREAL_ALLOWED_ORIGINS`, `SIDEREAL_TRUSTED_PROXIES` (`config.rs`). `siderealctl` reads the same database settings. | Evidence: `server/crates/server/src/config.rs`, `server/crates/server/src/main.rs`, `server/crates/server/src/bin/siderealctl.rs` |
| D2 | Does the ADR choose env-only, or allow a config file too? | Env only for now. The ADR allows a later config file whose keys map one-to-one to env names: `SIDEREAL_HTTP_TRUSTED_PROXIES` ↔ `http.trusted_proxies`. This story builds no config file. | User |
| D3 | How does an env name split into section and name? | `SIDEREAL_<SECTION>_<NAME>`, single underscores. The section comes from a closed list, so the first word after the prefix is the section and the rest is the name (lower-cased: `TRUSTED_PROXIES` → `trusted_proxies`). A new section needs a code and doc change. | User |
| D4 | Which sections exist, and what is each server setting's new name? | Sections `http`, `database`, `storage`. `PORT`→`SIDEREAL_HTTP_PORT`, `WEB_ROOT`→`SIDEREAL_HTTP_WEB_ROOT`, `SIDEREAL_ALLOWED_ORIGINS`→`SIDEREAL_HTTP_ALLOWED_ORIGINS`, `SIDEREAL_TRUSTED_PROXIES`→`SIDEREAL_HTTP_TRUSTED_PROXIES`, `DATABASE_URL`→`SIDEREAL_DATABASE_URL`, `DATABASE_STARTUP_TIMEOUT_SECONDS`→`SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS`, `DATABASE_MIGRATION_TIMEOUT_SECONDS`→`SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS`, `STORAGE_ROOT`→`SIDEREAL_STORAGE_ROOT`. | Assumption |
| D5 | How do Compose host settings stay distinct from server settings? | A reserved `host` section the server never reads: `SIDEREAL_HOST_PORT`, `SIDEREAL_HOST_BIND_ADDRESS`, `SIDEREAL_HOST_STORAGE_PATH`, `SIDEREAL_HOST_DATABASE_PATH`, `SIDEREAL_HOST_DATABASE_TLS_PATH` (today `SIDEREAL_PORT`, `SIDEREAL_BIND_ADDRESS`, `SIDEREAL_STORAGE_PATH`, `SIDEREAL_DATABASE_PATH`, `SIDEREAL_DATABASE_TLS_PATH`). | Assumption |
| D6 | When an old name is still set, what happens? | The server refuses to start, and the error names the old name and its new name. This covers the old server names and the old Compose host names: Compose passes any old host name it finds into the server's environment, so an old `SIDEREAL_PORT` is not silently ignored. | Assumption |
| D7 | Which variables stay out of the rename? | `POSTGRES_PASSWORD` stays, documented as an exception, because the Postgres image owns the name. Developer and test variables (`TEST_DATABASE_URL`, `SIDEREAL_GENERATE_SCHEMA`) stay, because Sam never types them. | Assumption |
| D8 | Do the Compose-owned names in `.env` (`COMPOSE_FILE`, `COMPOSE_PROJECT_NAME`) follow the scheme? | No. Docker Compose owns them, as the Postgres image owns `POSTGRES_PASSWORD`; the docs list them with that exception. | Evidence: `.env.example` (Docker Compose reads these names itself) |
| D9 | Which glossary terms does the story need? (Tentative until the user agrees.) | Add to `openspec/glossary.md`: **Setting** — one named value Sam sets to configure an instance, read from the environment as `SIDEREAL_<SECTION>_<NAME>`. **Section** — the group a setting belongs to (`http`, `database`, `storage`), from a closed list. **Host setting** — a setting in the reserved `host` section that only Compose reads, never the server. Update **Allowed origin** to name `SIDEREAL_HTTP_ALLOWED_ORIGINS`. | Assumption |

## Changes from the story

- Added: the Compose-owned names `COMPOSE_FILE` and `COMPOSE_PROJECT_NAME` are documented as exceptions with `POSTGRES_PASSWORD` (D8). The story did not mention them.
- Added: the start-up error also covers the old Compose host names (D6). The story's scope says only "the old name", which could mean server names alone.
- Added: three glossary terms and one glossary update (D9).
- Nothing cut or split out. The story stays one change of about eight to ten tasks.

Confirmed by user: no

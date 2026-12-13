<!-- Plain language: Help the next implementer find the approach, understand the choices and act on the plan. Explain necessary technical terms. Put each risk beside its mitigation and each open question beside the decision it affects. -->

## Context

- The server reads its eight settings in two files. `server/crates/server/src/config.rs` has one `*_from_env` function per setting (`DatabaseConfig::from_env`, `web_root_from_env`, `storage_root_from_env`, `allowed_origins_from_env`, `trusted_proxies_from_env`). `server/crates/server/src/main.rs` reads `PORT` inline. Each `*_from_env` wraps a pure `parse`-style function that takes the raw value, and the unit tests call those pure functions.
- `siderealctl` reads the database settings through the same `DatabaseConfig::from_env`.
- Error text names the settings in `config.rs` (`WebRootError`, `OverlapError`, origin and proxy errors), in `server/crates/core/src/database/mod.rs` and in `server/crates/core/src/storage.rs`. The 400 body `untrusted proxy: set SIDEREAL_TRUSTED_PROXIES` lives in the access layer.
- `compose.app.yml` already forwards `SIDEREAL_TRUSTED_PROXIES` and `SIDEREAL_ALLOWED_ORIGINS` as value-less `environment` entries. A value-less entry takes its value from the shell or `.env` when one is set, and is left out of the container when none is. The old-name markers use a related form, `NAME: ${NAME:+set}`, which passes `set` when the name has a value and an empty string when it has none (D-3).
- The verification scripts (`scripts/compose-config-check.sh`, `scripts/external-db-verify.sh`, `scripts/instance-verify.sh`, `scripts/e2e.sh`) already `unset` the names they must not inherit. Each list needs the new names and the old names.
- Developer and test variables keep their names (D7): `TEST_DATABASE_URL`, `SIDEREAL_GENERATE_SCHEMA`, `SIDEREAL_TARGET_LIMIT_MIB`, `SIDEREAL_DEV_PROXY_TARGET`, `SIDEREAL_VERIFY_PORT`, `SIDEREAL_E2E_*` and `SIDEREAL_CERTIFICATE_ENV_TEST`. None of them starts with a section word, so none reads as a setting.

## Goals / Non-Goals

**Goals:**

- One place in the server crate lists every setting name and every old name, so the names cannot drift between the readers, the old-name check and the error text.
- The old-name check runs first, in both binaries, before any setting is parsed.
- Every name change, in code, Compose, scripts, CI, docs and specs, lands in one pull request, so no commit leaves a mix of schemes.

**Non-Goals:**

- No config file and no config-loading library such as `figment`. The ADR allows a file later (D2).
- No refusal of unknown `SIDEREAL_*` names, such as typos. That is new behaviour beyond the rename.
- No change to any default, accepted value or parse rule.

## Test Seams

- **Primary test seam:** the server's existing integration tests in `server/crates/server/tests/`, which start the real `sidereal-server` and `siderealctl` binaries with a chosen environment and read their exit status, stdout and stderr. The old-name refusal and the port scenarios are tested here, in a new `tests/settings.rs`.
- **Existing seams reused:** the pure parse functions' unit tests in `config.rs`, which take values, not names, and stay unchanged; `scripts/compose-config-check.sh` (`mise run check-compose`) for the Compose scenarios: old-name markers, `SIDEREAL_HOST_PORT`, and the "formerly" errors; `scripts/instance-verify.sh` and `scripts/e2e.sh` for the scenarios about inherited old names.

## Scrutiny Tier & Blast Radius

- **Tier:** medium
- **Blast radius:** the `server` binary crate's configuration entry points, two error strings in `core`, every Compose file, `.env.example`, the `Dockerfile`, five scripts, CI, and docs. It touches no database schema, API shape, `plugin-abi` or pack. The access layer changes only one error string. The risk is breadth, a missed name somewhere, not depth.

## Decisions

### D-1: A `settings` module in the server crate owns every name

Add `server/crates/server/src/settings.rs`. It holds one constant per setting (`HTTP_PORT = "SIDEREAL_HTTP_PORT"`, …), and one table `OLD_NAMES: &[(&str, &str)]` of the thirteen old-to-new pairs from the spec. Every `*_from_env` function and every error message uses these constants. Error text built with `format!`/`concat!` from the constants keeps the names in step.

Alternative: replace the literals in place. That leaves thirteen names spread across three files and the old-name check in a fourth, with nothing that keeps them in step. Rejected.

The module lives in the `server` crate, not `core`. Setting names are deployment wiring, and `core`'s error text keeps naming the setting through a value that the server passes in, or through the shared constant if `core` already owns the message. See D-4.

### D-2: The old-name check is the first step of both binaries

`settings::refuse_old_names(env: impl Fn(&str) -> Option<OsString>) -> Result<(), OldNames>` walks `OLD_NAMES`. It collects each old name whose value is present and nonempty, and returns one error that lists every old name with its new name and no value. `main.rs` calls it before it reads any setting. `siderealctl` calls it after argument parsing, so `--help` still works, and before `DatabaseConfig::from_env`. Taking a lookup function keeps it unit-testable without changing the process environment.

An empty value is ignored (spec: "An empty old name is ignored"). For `WEB_ROOT`, `SIDEREAL_ALLOWED_ORIGINS`, `SIDEREAL_TRUSTED_PROXIES` and the Compose host names, empty already meant unset, so ignoring it loses nothing, and the check never trips on `SIDEREAL_TRUSTED_PROXIES=` copied from an old `.env`. For `STORAGE_ROOT` and the two timeouts, an empty value was a start-up error (`storage_root` and `seconds` in `config.rs`), so no working install holds one. After the change, an empty `STORAGE_ROOT` is ignored, and the server reads `SIDEREAL_STORAGE_ROOT` alone: unset, it runs database-only, as an unset `STORAGE_ROOT` did before. Ignoring the empty value also keeps the Compose markers of D-3 working, because an unset marker reaches the container as an empty string.

Alternative: refuse a present but empty old name too. That is stricter, but it trips on empty lines copied from an old `.env`, and it would refuse every Compose start, because an unset marker (D-3) arrives as an empty string. Rejected.

Alternative to forwarding values: pass the old names as value-less entries. That copies host paths and any database URL exported in the shell into the container, where `docker inspect` shows them. Rejected.

Alternative: accept old names as fallbacks with a warning. The story asks for a start-up error, and a fallback keeps two names alive after release. Rejected.

### D-3: Compose passes eight old names as presence markers

`compose.app.yml` lists `SIDEREAL_PORT`, `SIDEREAL_BIND_ADDRESS`, `SIDEREAL_STORAGE_PATH`, `SIDEREAL_DATABASE_PATH`, `SIDEREAL_DATABASE_TLS_PATH`, `SIDEREAL_ALLOWED_ORIGINS`, `SIDEREAL_TRUSTED_PROXIES` and `DATABASE_URL` as `NAME: ${NAME:+set}` entries, under a comment that says they exist only so the server can refuse them. The container gets `set` or an empty string, never the value, so no host path or database URL from the shell or `.env` reaches the container (compose-instance: "A bind override changes only where the data lives"). These are the old names that Sam could have in `.env` with an effect. `PORT`, `WEB_ROOT`, `STORAGE_ROOT` and the timeouts never reached the container from `.env`, so there is nothing to migrate and they get no marker.

The new host settings are interpolated (`${SIDEREAL_HOST_PORT:-5000}`) and never forwarded.

Required overrides keep the `${NAME:?message}` form, and the message names the old name: `${SIDEREAL_HOST_STORAGE_PATH:?set SIDEREAL_HOST_STORAGE_PATH (formerly SIDEREAL_STORAGE_PATH) in .env to an existing host directory}`. Compose fails at configuration, before the server could refuse the old name. So this message is the only place Sam learns about the rename on that path.

### D-4: Error text in `core` names the new setting

`core`'s `DatabaseError` and `StorageError` messages name `DATABASE_URL` and `STORAGE_ROOT` today. They change to `SIDEREAL_DATABASE_URL` and `SIDEREAL_STORAGE_ROOT` as plain string edits. `core` stays domain-agnostic. A setting name in an error message is deployment vocabulary, not astronomy, so the architecture lint is unaffected. Moving these messages to the `server` crate would be a larger refactor than the rename needs.

### D-5: Scripts unset old and new names alike

Each script that isolates itself from the caller's shell extends its `unset` list or `case` pattern with the new names and keeps the old ones. `compose-config-check.sh` and `external-db-verify.sh` already unset `SIDEREAL_*` by pattern. They add `DATABASE_URL`, `STORAGE_ROOT`, `PORT` and `WEB_ROOT` where those are missing. `e2e.sh` unsets the old names, so a contributor's old `DATABASE_URL` cannot make the run's server refuse to start (spec: dev-commands, "An inherited old setting name is ignored").

### D-6: The scheme gets an ADR

The naming scheme is a public contract for every install once `main` releases, and a later config file must follow it. So it gets a record in the ADR step: env-only now, `SIDEREAL_<SECTION>_<NAME>` with single underscores and a closed section list, a reserved `host` section, the one-to-one key mapping for a later config file (`SIDEREAL_HTTP_TRUSTED_PROXIES` ↔ `http.trusted_proxies`), exceptions for names other software owns, and the rule that developer and test variables never start with `SIDEREAL_` followed by a section word or `HOST_`.

## Risks / Trade-offs

- [A name is missed in some file, and that path breaks silently.] → The spec's grep scenarios (`.env.example`, the server crate's `std::env` reads) and a task-level `rg` sweep for each old name across the repo. The only hits allowed are the old-names table and the refusal tests, the marker block, the "formerly" messages, the install guide's migration table, ADR-021, the scripts' unset lists, `openspec/changes/`, the main specs in `openspec/specs/` until this change is archived, and `CHANGELOG.md`.
- [A contributor's shell exports a generic old name such as `DATABASE_URL` or `PORT` for other tools, and `mise run dev` now refuses to start.] → The error says exactly which name to unset or rename. `CONTRIBUTING.md` names `SIDEREAL_DATABASE_URL` for `mise run dev`. The e2e and instance-verify tasks unset old names, so only the interactive dev server is affected, and there the refusal is the intended nudge.
- [Single underscores make a section with a two-word name ambiguous.] → The section list is closed, and every section is one word. The ADR says a new section is one word and needs a code and doc change (D3).
- [The marker block in `compose.app.yml` is dead weight once every install has migrated.] → It is eight lines with a comment. A later change can remove it with the old-name table.

## Migration & Rollback

- Nothing has released from `main`. Contributors and test instances rename their `.env` entries once, using the table in `docs/install.md`. The server's refusal lists every rename that is still needed.
- No data migration. Rollback is `git revert` of the pull request, after which the old names work again and the new names are ignored. So before restarting a reverted instance, restore the old names in `.env` and in any exported shell variables. Then check with `docker compose config` that the published address, port and bind-mount sources are the ones the instance had. Without that step, a reverted instance falls back to the defaults: it publishes on `0.0.0.0` even if `SIDEREAL_HOST_BIND_ADDRESS` held `127.0.0.1`. Restoring `.env` keeps `POSTGRES_PASSWORD` and the volumes as they are.

## Story

#574 config-file — Sam configures Sidereal in one sidereal.toml, with secrets pulled in from the environment or files.
https://github.com/sidereal-io/sidereal/issues/574

## Decisions

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | How does the server find `sidereal.toml`? | At the fixed default path `/etc/sidereal/sidereal.toml`, or at the path a `--config <path>` flag gives. The server and `siderealctl` take the flag (D11 narrows the original answer, which also named the preview worker). No environment variable names the path. | User |
| D2 | Does a missing config file stop start-up, or mean "use defaults"? | It always stops start-up, with an error that names the path. This holds for the default path and for a path given with `--config`. | User |
| D3 | What is the syntax for a reference? | Inline in any string: `${VAR}` for an environment variable and `${file:/path}` for a file. `$${` writes a literal `${`. | User |
| D4 | What happens when a contributor still exports a name the server used to read, such as `DATABASE_URL`? | The server ignores it. It never reads `DATABASE_URL`, `WEB_ROOT`, `STORAGE_ROOT`, `PORT` or the other names `main` reads today, unless the config file references one. | User |
| D5 | Keep the section and key names agreed on #572, or change them for TOML? | Keep them: `http.port`, `http.web_root`, `http.allowed_origins`, `http.trusted_proxies`, `database.url`, `database.startup_timeout_seconds`, `database.migration_timeout_seconds` and `storage.root`. | User |
| D6 | Can an environment variable set a setting that the file does not reference? | Yes, in the style of Backstage's `APP_CONFIG_*`: an environment variable can set any setting. The file is then no longer the whole truth. The design proposes the variable names and their precedence over the file. The `SIDEREAL_<SECTION>_<NAME>` names from #572 are the obvious candidate. | User |
| D7 | Are `allowed_origins` and `trusted_proxies` TOML arrays, rather than comma-separated strings? | Yes, arrays only, such as `trusted_proxies = ["172.18.0.1", "10.0.0.0/8"]`. Each item is still checked as it is today. | Assumption |
| D8 | What does the server do with a section or key in `sidereal.toml` it does not know? | It refuses to start, and names the unknown key but never its value. A typo such as `trusted_proxy` would otherwise be ignored without a word, and that is a security setting. | Assumption |
| D9 | How does the default Compose install get the database password to the app? | Compose passes `POSTGRES_PASSWORD` into the app container as an environment variable, and the image's default `sidereal.toml` references it inside `database.url`. Install stays one command. `.env` keeps `POSTGRES_PASSWORD`. | Assumption |
| D10 | Do you agree the definitions of setting, section, config file, reference and host setting? | Yes. They are written to `openspec/glossary.md` as the packet's "Tentative terms" proposed them. | User |
| D11 | Should the preview worker take `--config`? It reads no settings: the server starts it with an empty environment and passes only `--budget`, `--self-check` and the media type. | No. Only `sidereal-server` and `siderealctl` read `sidereal.toml` and take `--config`. The worker does not change. | Assumption |
| D12 | How does Compose give the app Sam's `sidereal.toml`? | `compose.app.yml` always mounts `./sidereal.toml` read-only at `/etc/sidereal/sidereal.toml`. The repo tracks `sidereal.example.toml`; git ignores `sidereal.toml`, as it ignores `.env`. The install guide adds one step: `cp sidereal.example.toml sidereal.toml`. Skipping it makes Compose stop with an error about the missing mount. | Assumption |
| D13 | How does the plan keep a config file that holds a password from being served from `http.web_root`? | The server refuses to start when the config file lies inside `http.web_root`, like the existing storage overlap check. The install guide warns against keeping referenced secret files there. Raised by plan review round 1. | Assumption |
| D14 | Which checks does `siderealctl` run on the config file? | It rejects invalid TOML and unknown keys, like the server, but expands references and checks values only for the database settings. A broken `storage.root` or web root then cannot block an admin password reset. Raised by plan review round 1. | Assumption |
| D15 | How does `mise run server` handle `.workspace/dev/sidereal.toml` after the fixture's port changes, and an edited `http.port` under `mise run dev`? | It keeps the file. When the file's `database.url` differs from the fixture's URL, it prints a note, without the URL, saying to delete the file to regenerate it. `CONTRIBUTING.md` says that port 5000 is the default target of the web shell dev server's proxy, and that `SIDEREAL_DEV_PROXY_TARGET` must match a changed `http.port`. Raised by plan review round 1; the port guidance was corrected after round 2. | Assumption |
| D16 | How does the plan handle a symbolic link or mount that exposes `sidereal.toml` or a referenced secret file inside `http.web_root`? | It is the operator's job, as it already is for managed storage. The install guide says that no link or mount may expose the config file or a referenced secret file inside `http.web_root`. The server keeps its direct-placement check (D13). Raised by plan review round 2. | Assumption |
| D17 | When the file holds an out-of-range value, such as `startup_timeout_seconds = 0`, and a valid override is set, does start-up stop? | No. Types are checked on the raw file, and ranges only on the value the server will use. The settings spec says so, with a scenario where a valid override hides an out-of-range file value. Raised by plan review round 2. | Assumption |
| D18 | What recovery command does the install guide give when the app container cannot start? | `docker compose run --rm --no-deps app siderealctl reset-admin-password --password-stdin`, which uses the app service's mounts, environment and network. A Docker-backed Compose check covers it. Raised by plan review round 2. | Assumption |

## Changes from the story

- **Environment overrides added (D6).** Scope item 3 said the server reads no setting from the environment except through a reference. The user reversed this: an environment variable can now set any setting, as Backstage allows. The design proposes the names and the precedence. The `settings` spec and the new ADR say that the file is no longer the only source.
- **Compose passes one value through the environment (D9).** Scope item 5 said Compose passes no setting's value through the container's environment. Compose now passes `POSTGRES_PASSWORD` into the app container, and only the default `sidereal.toml` reads it, through a reference. No setting is passed whole.

- **Install gains a copy step (D12).** The story wanted a first install with no edits. Sam now copies `sidereal.example.toml` to `sidereal.toml` once, as they copy `.env.example`, and needs no edits to it for a bundled install.

Nothing was split out. The story stays Size M.

Confirmed by user: yes

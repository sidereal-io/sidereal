# ci Specification

## Purpose

CI runs the checks that match what a pull request or a push to `main` changes, and code scanning runs on every pull request. `main` builds and releases nothing, and a weekly scan watches the `v0.x` maintenance branch for known vulnerabilities.

Every scenario in this spec that runs `yq` uses version 4 (the Go implementation). mise does not provide it, so a reviewer installs it first.

## Requirements

### Requirement: Every CI job installs its tools from mise.lock

Every job in `.github/workflows/ci.yml` SHALL install the tools its checks use from `mise.lock`, and SHALL have no Nix step. It SHALL install only the releases that `mise.lock` pins: when `mise.lock` does not match `mise.toml`, the job fails rather than resolving a release of its own. No other step SHALL install a tool that `mise.toml` names. The GitHub runner provides Docker and jq.

#### Scenario: No job uses Nix

- **WHEN** a reviewer runs `grep -n -i 'nix' .github/workflows/ci.yml`
- **THEN** the search finds no match

#### Scenario: The server job installs its tools only through mise

- **WHEN** a reviewer runs `yq '.jobs.server.steps[] | select(has("uses")) | .uses | sub("@.*", "")' .github/workflows/ci.yml`
- **THEN** the output is exactly three lines, in this order: `actions/checkout`, `jdx/mise-action`, and `Swatinem/rust-cache`

#### Scenario: The web, openspec, compose and lets-spec jobs install their tools only through mise

- **WHEN** a reviewer runs `yq '.jobs.<job>.steps[] | select(has("uses")) | .uses | sub("@.*", "")' .github/workflows/ci.yml` for each of `web`, `openspec`, `compose` and `lets-spec`
- **THEN** each output is exactly two lines, in this order: `actions/checkout` and `jdx/mise-action`

#### Scenario: The e2e job installs its tools only through mise

- **WHEN** a reviewer runs `yq '.jobs.e2e.steps[] | select(has("uses")) | .uses | sub("@.*", "")' .github/workflows/ci.yml`
- **THEN** the output is exactly four lines, in this order: `actions/checkout`, `jdx/mise-action`, `Swatinem/rust-cache`, and `actions/upload-artifact`

#### Scenario: Every job sets locked installation

- **WHEN** a reviewer runs `yq '.jobs[].steps[] | select(.uses == "jdx/mise-action*") | .with.install_args' .github/workflows/ci.yml | sort -u`
- **THEN** the output is exactly one line: `--locked`

#### Scenario: A stale lock fails the job

- **WHEN** a pull request adds a tool to `mise.toml` and does not change `mise.lock`
- **THEN** the `server` job fails on that pull request, in its mise install step

### Requirement: Every CI job runs its tool commands through mise

Every step in `.github/workflows/ci.yml` SHALL run each command that needs a tool from `mise.lock` through mise: as `mise exec -- <command>`, or inside a mise task that the step runs as `mise run <task>`. A step that caches cargo's build output SHALL run its own Rust commands through mise, so it installs no Rust of its own.

#### Scenario: Every tool command runs through mise

- **WHEN** a reviewer runs `yq '.jobs[].steps[] | select(has("run")) | .run' .github/workflows/ci.yml | grep -nE '(^|[ (])(cargo|pnpm|lets|openspec) ' | grep -v 'mise exec -- '`
- **THEN** the search finds no match

#### Scenario: The cache step uses mise's Rust

- **WHEN** a reviewer runs `yq '.jobs[].steps[] | select(.uses == "Swatinem/rust-cache*") | .with.cmd-format' .github/workflows/ci.yml`
- **THEN** the output is at least one line
- **AND** every line of the output is `mise exec -- {0}`

### Requirement: Every CI job runs its checks as one task

Every job in `.github/workflows/ci.yml` SHALL run its checks as one mise task, and SHALL run no check that the task does not run. The `lets-spec` and `e2e` jobs are exempt from this requirement only. They still install their tools from `mise.lock` and run them through mise.

#### Scenario: A check in the recipe fails

- **WHEN** a pull request changes a file under `server/crates/` so that `cargo fmt --check` reports a difference
- **THEN** the `server` job fails on that pull request

### Requirement: The lets-spec job checks the Let's Spec files

The `lets-spec` job SHALL run `mise exec -- lets sync --check` instead of a mise task. It checks the files that Let's Spec writes, not the project's code, and `mise run check` does not run it.

#### Scenario: The lets-spec job runs one check step

- **WHEN** a reviewer runs `yq '.jobs.lets-spec.steps[] | select(has("run")) | .run' .github/workflows/ci.yml`
- **THEN** the output is exactly one line: `mise exec -- lets sync --check`

#### Scenario: A Let's Spec file differs from the release

- **WHEN** a pull request changes a file under `.agents/skills/lets-plan/`
- **THEN** the `lets-spec` job fails on that pull request

### Requirement: The e2e job builds the server before the end-to-end gate

The `e2e` job SHALL run these steps in order: start the database fixture, build the server, install Chromium with its system libraries, run `mise run e2e`, and stop the fixture. Building first keeps compiling out of the end-to-end runner's 300-second wait for the server's listening line. Chromium's system libraries need root, which the `e2e` task does not have, so they install in their own step.

#### Scenario: The server is built before the browser and the gate

- **WHEN** a reviewer runs `yq '.jobs.e2e.steps[] | select(has("run")) | .run' .github/workflows/ci.yml`
- **THEN** a line containing `mise exec -- cargo build -p sidereal-server` comes before a line containing `mise exec -- pnpm exec playwright install --with-deps chromium`
- **AND** that line comes before the line `mise run e2e`

### Requirement: Each CI job runs its own check task

The `compose` job's task is `check-compose`. The `server` job's task is `check-server`. The `web` job's task is `check-web`. The `openspec` job's task is `check-openspec`. Each job SHALL run its task as `mise run <task>`. `mise run check` SHALL run `check-compose`, then `check-openspec`, then `check-server`, then `check-web`, so a contributor and CI run the same gates.

#### Scenario: The compose job has one check step

- **WHEN** a reviewer runs `yq '.jobs.compose.steps[] | select(has("run")) | .run' .github/workflows/ci.yml`
- **THEN** the output is exactly one line: `mise run check-compose`

#### Scenario: The server job has one check step

- **WHEN** a reviewer runs `yq '.jobs.server.steps[] | select(has("run")) | .run' .github/workflows/ci.yml | grep 'check-'`
- **THEN** the output is exactly one line: `mise run check-server`

#### Scenario: The web job has one check step

- **WHEN** a reviewer runs `yq '.jobs.web.steps[] | select(has("run")) | .run' .github/workflows/ci.yml`
- **THEN** the output is exactly one line: `mise run check-web`

#### Scenario: The openspec job has one check step

- **WHEN** a reviewer runs `yq '.jobs.openspec.steps[] | select(has("run")) | .run' .github/workflows/ci.yml`
- **THEN** the output is exactly one line: `mise run check-openspec`

#### Scenario: The local gate runs the same recipe

- **WHEN** a reviewer runs `mise tasks info check --json | jq -r '.run[].task'` at the repo root
- **THEN** the output is exactly four lines, in this order: `check-compose`, `check-openspec`, `check-server`, `check-web`

### Requirement: The server job fails when any server check fails

The `server` job's checks are the Rust format check, clippy with warnings denied, the tests, and the dependency-direction lint. The job SHALL fail when any check fails.

#### Scenario: A server test fails

- **WHEN** a pull request changes a file under `server/crates/` so that `cargo test` reports a failing test
- **THEN** the `server` job fails on that pull request

### Requirement: The web checks run when server or web code changes

A CI job named `web` SHALL run the web checks. The job lives in the workflow file `.github/workflows/ci.yml`. It SHALL run on every pull request, and on every push to `main`, that triggers that workflow. The same files trigger the `server` job.

The checks are the six checks of `mise run check-web`: the type check, the lint, the format check, the `DESIGN.md` lint, the token drift check, and the unit tests of the web shell in `web/`. The job SHALL fail when any check fails.

#### Scenario: A pull request changes web code

- **WHEN** a pull request changes a file under `web/src/`
- **THEN** the `web` job runs on that pull request

#### Scenario: A pull request changes only server code

- **WHEN** a pull request changes files under `server/` only
- **THEN** the `web` job runs on that pull request

#### Scenario: A pull request changes only DESIGN.md

- **WHEN** a pull request changes `DESIGN.md` only
- **THEN** the `web` job runs on that pull request

#### Scenario: DESIGN.md changed, but the token file did not

- **WHEN** a pull request changes a token's value in `DESIGN.md` and does not change `web/src/styles/tokens.css`
- **THEN** the `web` job fails on that pull request

#### Scenario: A pull request changes only documentation

- **WHEN** a pull request changes files under `docs/` only
- **THEN** GitHub does not run the `web` job on that pull request

#### Scenario: A merge to main changes web code

- **WHEN** a commit that changes a file under `web/src/` is pushed to `main`
- **THEN** the `web` job runs on that push

#### Scenario: A web check fails

- **WHEN** a pull request changes a file under `web/src/` so that the format check reports a difference
- **THEN** the `web` job fails on that pull request

### Requirement: Code scanning covers the Rust and TypeScript code on main

CodeQL SHALL analyze the Rust code and the TypeScript code on every pull request to `main` and on every push to `main`, whatever files the change touches. The CodeQL workflow SHALL have no path filter. Every pull request to `main` therefore has CodeQL results for both languages.

The CodeQL workflow on `main` SHALL NOT name the `v0.x` branch. The `v0.x` branch runs its own code scanning.

#### Scenario: A server-only pull request gets results for both languages

- **WHEN** a pull request to `main` changes files under `server/` only
- **THEN** the CodeQL workflow runs on that pull request
- **AND** the pull request's checks list a completed CodeQL analysis for Rust and one for JavaScript and TypeScript

#### Scenario: The CodeQL workflow has no path filter

- **WHEN** a reviewer reads `.github/workflows/codeql.yml`
- **THEN** its `on` block contains no `paths` or `paths-ignore` key
- **AND** no other workflow file defines a CodeQL job

#### Scenario: The CodeQL workflow targets main only

- **WHEN** a reviewer runs `grep -n 'v0.x' .github/workflows/codeql.yml`
- **THEN** the search finds no match

### Requirement: Main builds and releases nothing

No workflow on `main` SHALL build or push a container image, or publish a release. `main` SHALL NOT hold the v0.10.x workflows `docker-build-push.yml`, `docker-build-test.yml`, or `release.yml`.

#### Scenario: The v0.10.x workflows are gone

- **WHEN** a reviewer runs `ls .github/workflows/docker-build-push.yml .github/workflows/docker-build-test.yml .github/workflows/release.yml` on `main`
- **THEN** the command reports that none of the three files exists

#### Scenario: A merge to main publishes no image

- **WHEN** a commit is pushed to `main`
- **THEN** no workflow run pushes an image to `ghcr.io/sidereal-io/sidereal`

#### Scenario: A version tag is pushed from main

- **WHEN** someone pushes a tag that matches `v*.*.*` and points at a commit on `main`
- **THEN** GitHub starts no release workflow for that tag

### Requirement: Each workflow grants only the token access it needs

`ci.yml` SHALL grant its jobs `contents: read` and no other permission. `codeql.yml` and `v0-security-scan.yml` SHALL grant `contents: read` and `security-events: write`, and no other permission. None of these three workflows SHALL refer to a repository secret.

#### Scenario: The CI workflow can only read

- **WHEN** a reviewer runs `yq '[.permissions, .jobs[].permissions] | map(select(. != null))' .github/workflows/ci.yml`
- **THEN** the output lists only `contents: read`

#### Scenario: The scanning workflows can only read code and write results

- **WHEN** a reviewer runs the same command on `codeql.yml` and on `v0-security-scan.yml`
- **THEN** each output lists only `contents: read` and `security-events: write`

#### Scenario: No workflow uses a secret

- **WHEN** a reviewer runs `grep -n 'secrets' .github/workflows/ci.yml .github/workflows/codeql.yml .github/workflows/v0-security-scan.yml`
- **THEN** the search finds no match

### Requirement: A weekly scan checks v0.x for known vulnerabilities

Dependabot alerts read the default branch only, so they do not cover `v0.x`. The workflow `v0-security-scan.yml` fills that gap for the `v0.x` branch's dependency manifests, such as its npm lockfile.

The workflow lives on `main` because GitHub runs scheduled workflows from the default branch only. It SHALL meet these rules:

- It runs at 06:00 UTC every Monday, and on manual dispatch.
- It checks out the `v0.x` branch at the root of its workspace. It does not check out `main`.

#### Scenario: The scan runs every Monday

- **WHEN** a reviewer runs `yq '.on | keys' .github/workflows/v0-security-scan.yml`
- **THEN** the output lists exactly `schedule` and `workflow_dispatch`
- **AND** `yq '.on.schedule[].cron' .github/workflows/v0-security-scan.yml` prints exactly one line: `0 6 * * 1`

#### Scenario: The scan checks out v0.x at the workspace root

- **WHEN** a reviewer runs `yq '.jobs[].steps[] | select(.uses == "actions/checkout*") | .with | [.ref, .path]' .github/workflows/v0-security-scan.yml`
- **THEN** the output lists `v0.x` for `ref`, and `null` for `path`
- **AND** the job has exactly one checkout step

### Requirement: The weekly scan looks for known vulnerabilities only

`v0-security-scan.yml` SHALL scan for known vulnerabilities only. It does not scan container images, and it does not look for secrets. `v0.x` scans its image on every push and pull request.

#### Scenario: Every scan step looks for vulnerabilities in the workspace

- **WHEN** a reviewer runs `yq '.jobs[].steps[] | select(.uses == "aquasecurity/trivy-action*") | .with | [."scan-type", ."scan-ref", .scanners]' .github/workflows/v0-security-scan.yml`
- **THEN** every step in the output lists `fs`, `.`, and `vuln`

### Requirement: The weekly scan uploads results for the v0.x commit it checked

`v0-security-scan.yml` SHALL meet these rules:

- It uploads results with the ref `refs/heads/v0.x` and the commit SHA it checked out. The category is `v0.x/trivy/dependencies`. Each result names a file path as it appears on the `v0.x` branch.
- After the upload, it fails the run when it finds a vulnerability rated high or critical.

#### Scenario: The upload names v0.x and the commit it scanned

- **WHEN** a reviewer runs `yq '.jobs[].steps[] | select(.uses == "github/codeql-action/upload-sarif*") | .with' .github/workflows/v0-security-scan.yml`
- **THEN** the output sets `ref` to `refs/heads/v0.x` and `category` to `v0.x/trivy/dependencies`
- **AND** it sets `sha` to the `commit` output of the checkout step

#### Scenario: A high or critical finding fails the run

- **WHEN** a reviewer runs `yq '.jobs[].steps[] | select(.with."exit-code" == "1") | .with.severity' .github/workflows/v0-security-scan.yml`
- **THEN** the output is exactly one line: `HIGH,CRITICAL`
- **AND** that step comes after the upload step in the job

#### Scenario: A manual run uploads results for the v0.x commit it scanned

- **WHEN** the maintainer records the output of `git ls-remote origin refs/heads/v0.x`
- **AND** runs `v0-security-scan.yml` by hand on `main`, with no push to `v0.x` before the run finishes
- **AND** runs `gh api 'repos/sidereal-io/sidereal/code-scanning/analyses?ref=refs/heads/v0.x' --jq '[.[] | select(.category == "v0.x/trivy/dependencies")][0] | .commit_sha, .created_at'`
- **THEN** the first printed line equals the recorded commit SHA
- **AND** the second printed line is a time later than the moment the run started

#### Scenario: Alerts point at files on v0.x

- **WHEN** a manual run has uploaded at least one result
- **AND** the maintainer runs `gh api 'repos/sidereal-io/sidereal/code-scanning/alerts?ref=refs/heads/v0.x&tool_name=Trivy' --jq '.[].most_recent_instance.location.path'`
- **THEN** for every printed path, `git cat-file -e origin/v0.x:<path>` exits with status 0

### Requirement: The weekly scan pins third-party actions

Every action that `v0-security-scan.yml` uses from outside GitHub's `actions/` and `github/` organisations SHALL be pinned to a full 40-character commit SHA.

#### Scenario: Third-party actions are pinned

- **WHEN** a reviewer lists every `uses:` value in `v0-security-scan.yml` that does not start with `actions/` or `github/`
- **THEN** every value ends with `@` followed by 40 hexadecimal characters

### Requirement: Scan categories identify the code line and target

Security uploads SHALL use these fixed categories:

| Code line | Target | Category |
| --- | --- | --- |
| main | CodeQL Rust | `main/codeql/rust` |
| main | CodeQL JavaScript/TypeScript | `main/codeql/javascript-typescript` |
| v0.x | CodeQL JavaScript/TypeScript | `v0.x/codeql/javascript-typescript` |
| v0.x | Trivy container | `v0.x/trivy/image` |
| v0.x | Trivy dependencies | `v0.x/trivy/dependencies` |
| v0.x release tag | Trivy release validation | `v0.x/trivy/release-image` |

#### Scenario: Maintenance source analysis has a separate identity

- **WHEN** CodeQL uploads JavaScript/TypeScript results for a PR to `v0.x` and a push to `v0.x`
- **THEN** both analysis records have category `v0.x/codeql/javascript-typescript`
- **AND** neither record uses the main JavaScript/TypeScript category

### Requirement: Pull request and branch uploads share one category per target

PR and target-branch uploads SHALL share the category for their code line and scan target. Categories SHALL NOT include a PR number, feature branch name, or release version.

PR uploads SHALL use the PR ref and analyzed commit. Sharing a category SHALL NOT redirect PR results to the target branch ref.

#### Scenario: Main CodeQL matches its branch baseline

- **WHEN** a successful PR analysis and its main baseline analyze the same language
- **THEN** both analysis records have `main/codeql/rust` or `main/codeql/javascript-typescript`, matching that language
- **AND** the PR record names its PR ref rather than `refs/heads/main`

#### Scenario: Maintenance container results compare with their branch

- **WHEN** a successful `v0.x/trivy/image` baseline exists on `v0.x`
- **AND** a later PR container scan uploads successfully
- **THEN** both analysis records have category `v0.x/trivy/image`
- **AND** the PR result check does not skip because a matching baseline is missing

#### Scenario: Release uploads do not create a category per version

- **WHEN** release validation uploads results for two different release tags
- **THEN** both analysis records use `v0.x/trivy/release-image`
- **AND** each record keeps its own tag ref and analyzed commit

### Requirement: Branch container scans analyze their own run's image

Branch container scans SHALL analyze the immutable AMD64 image digest produced by the same workflow run. Their uploads SHALL retain that run's branch ref and commit SHA.

#### Scenario: Two pushes overlap while publishing the branch image

- **WHEN** a newer push replaces the mutable branch image tag before an earlier run scans
- **THEN** the earlier scan uses its own uploaded AMD64 build digest
- **AND** its analysis record retains the earlier run's commit SHA

### Requirement: Maintenance scans preserve existing checks and policies

Maintenance branch and PR triggers SHALL target `v0.x` only. Exactly one workflow SHALL upload PR container SARIF results. Other container checks SHALL preserve smoke tests and text vulnerability reports.

Every maintenance Trivy action reference SHALL use a reviewed full commit SHA. CodeQL SHALL analyze maintenance JavaScript/TypeScript without an application build.

#### Scenario: A PR has one container SARIF owner

- **WHEN** a reviewer inspects all maintenance PR workflows
- **THEN** exactly one workflow contains a container SARIF upload
- **AND** the Docker smoke-test command and text vulnerability-report step remain present

#### Scenario: Maintenance CodeQL needs no build

- **WHEN** a reviewer inspects the maintenance CodeQL job
- **THEN** its build mode is `none`
- **AND** it has no CodeQL autobuild step

#### Scenario: Maintenance triggers and Trivy pins are explicit

- **WHEN** a reviewer inspects maintenance workflow branch filters and Trivy references
- **THEN** each push or PR branch filter names only `v0.x`
- **AND** every Trivy action reference ends with a full 40-character hexadecimal commit SHA

### Requirement: Maintenance reports tell a scanner failure from a clean scan

Reports SHALL distinguish scanner failure from a successful scan with no findings. Removing a duplicate SARIF scan SHALL NOT leave references to its missing step outcome.

#### Scenario: The text report fails

- **WHEN** the Docker test workflow's vulnerability-report step fails
- **THEN** the PR summary does not report a successful security check or zero vulnerabilities

### Requirement: Release validation keeps its blocking policy

Release validation SHALL preserve its blocking exit code, ignore-unfixed setting, severity selection, and ignore-file policy. It SHALL attempt SARIF upload after scan failure whenever the result file exists.

#### Scenario: A release scan finds a blocking vulnerability

- **WHEN** release validation finds a vulnerability blocked by its existing policy
- **THEN** validation exits unsuccessfully
- **AND** the SARIF upload step runs if its result file exists

### Requirement: Setup retirement follows verified replacement

Maintainers SHALL record the exact tool, category, analysis key, ref, timestamp, and finding count before retiring a setup.

Maintainers SHALL verify replacement uploads before deleting retired setups. Branch targets require successful branch analyses; release validation requires a successful analysis on a legitimate release tag.

Maintainers SHALL delete only the recorded retired setups. Current main source coverage and the maintenance dependency scan SHALL remain configured.

#### Scenario: Replacement upload has not succeeded

- **WHEN** a branch target has no successful replacement analysis on its target branch
- **THEN** the migration inventory records its predecessor as retained

#### Scenario: Historical TypeScript main results are retired

- **WHEN** a maintainer removes obsolete main setups after replacement verification
- **THEN** the deleted setup identities are a subset of the recorded retired identities
- **AND** successful analyses remain for both current main CodeQL categories
- **AND** the maintenance dependency setup remains configured

### Requirement: Each pull-request target needs a verified pull request comparison

For every PR-capable target, maintainers SHALL also verify a subsequent PR comparison. This includes both main CodeQL languages, maintenance CodeQL, and maintenance container analysis.

#### Scenario: A PR-capable target has no PR comparison yet

- **WHEN** a PR-capable target has a successful replacement analysis on its branch but no subsequent PR comparison
- **THEN** the migration inventory records its predecessor as retained

### Requirement: The retired release setup stays until a legitimate release

Maintainers SHALL retain the retired release setup until a legitimate release produces replacement evidence. They SHALL NOT create a release solely to verify this migration.

#### Scenario: Release replacement has no legitimate tag analysis

- **WHEN** no legitimate release has uploaded a successful `v0.x/trivy/release-image` analysis
- **THEN** the migration inventory records the old release setup as retained
- **AND** the migration creates no release solely to retire that setup

### Requirement: A controlled pull request demonstrates a new container finding

A controlled PR SHALL demonstrate a new container finding under `v0.x/trivy/image`. The fixture SHALL NOT remain in the final implementation branch.

#### Scenario: A controlled PR introduces a container finding

- **WHEN** a temporary PR introduces a scanner-detectable vulnerability absent from its established baseline
- **THEN** its uploaded container SARIF contains that new finding
- **AND** its Trivy result check compares against `v0.x` without a missing-baseline skip
- **AND** the final implementation diff contains no vulnerable fixture

### Requirement: Dependabot PR automation accepts both maintained target branches

The default-branch Dependabot auto-merge workflow SHALL accept `pull_request_target` events for PRs targeting `main` or `v0.x`. It SHALL exclude other target branches. Existing Dependabot identity checks and patch/minor eligibility policy SHALL remain in force.

#### Scenario: Maintenance update opens

- **WHEN** Dependabot opens an eligible minor update targeting `v0.x`
- **THEN** the default-branch auto-merge workflow accepts the event

#### Scenario: Main update opens

- **WHEN** Dependabot opens an eligible patch update targeting `main`
- **THEN** the default-branch auto-merge workflow accepts the event

#### Scenario: Update targets another branch

- **WHEN** Dependabot opens an update targeting a branch other than `main` or `v0.x`
- **THEN** the auto-merge workflow does not accept the event

### Requirement: Dependabot PR freshness uses the PR target

After enabling auto-merge, the workflow SHALL compare the PR head against the PR's base branch. It SHALL request a branch update only when that comparison reports that the head is behind, using the expected PR head SHA.

#### Scenario: Maintenance head is behind its base

- **WHEN** auto-merge is enabled for a PR targeting `v0.x` whose head is behind `v0.x`
- **THEN** freshness is checked against `v0.x` and a branch update is requested with the expected head SHA

#### Scenario: Main head is behind its base

- **WHEN** auto-merge is enabled for a PR targeting `main` whose head is behind `main`
- **THEN** freshness is checked against `main` and a branch update is requested with the expected head SHA

#### Scenario: Head is current

- **WHEN** the PR head is current with its base branch
- **THEN** no branch update is requested

### Requirement: The OpenSpec checks run on every pull request

A CI job named `openspec` SHALL run the OpenSpec checks. The job lives in the workflow file `.github/workflows/ci.yml`. It SHALL run on every pull request, and on every push to `main`, that triggers that workflow.

The checks are those of `mise run check-openspec`: strict validation of every spec and every active change. The job SHALL fail when validation reports an error or a warning.

#### Scenario: A pull request changes only a spec

- **WHEN** a pull request changes only a file under `openspec/specs/`
- **THEN** the `openspec` job runs on that pull request

#### Scenario: A spec warning fails the job

- **WHEN** a pull request shortens one spec's Purpose section under `openspec/specs/` to the word `Short.`
- **THEN** the `openspec` job fails on that pull request

#### Scenario: An invalid change fails the job

- **WHEN** a pull request adds a requirement with no scenario to a delta spec in an active change under `openspec/changes/`
- **THEN** the `openspec` job fails on that pull request

### Requirement: CI runs the database fixture through its mise tasks

The `server` and `e2e` jobs SHALL start the database fixture with `mise run db-up`, and SHALL stop it with `mise run db-down` in a step that runs even when an earlier step failed. The `server` job SHALL read its test URL from `mise run db-test-url`. The `e2e` job SHALL pass no database URL to `mise run e2e`, neither as `DATABASE_URL` nor as `SIDEREAL_DATABASE_URL`, because the e2e task makes its own throwaway database.

#### Scenario: The server job uses the fixture tasks

- **WHEN** a reviewer runs `yq '.jobs.server.steps[] | select(has("run")) | .run' .github/workflows/ci.yml | grep -oE 'mise run db-[a-z-]+'`
- **THEN** the output is exactly three lines, in this order: `mise run db-up`, `mise run db-test-url`, `mise run db-down`

#### Scenario: The e2e job uses the fixture tasks

- **WHEN** a reviewer runs `yq '.jobs.e2e.steps[] | select(has("run")) | .run' .github/workflows/ci.yml | grep -oE 'mise run db-[a-z-]+'`
- **THEN** the output is exactly two lines, in this order: `mise run db-up`, `mise run db-down`

#### Scenario: The e2e job sets no database URL

- **WHEN** a reviewer runs `yq '[(.env, .jobs.e2e.env, .jobs.e2e.steps[].env) | select(. != null) | keys | .[] | select(. == "DATABASE_URL" or . == "SIDEREAL_DATABASE_URL")] | length' .github/workflows/ci.yml`
- **THEN** it exits with status 0 and prints `0`, because no workflow, job or step environment block that the `e2e` job uses sets `DATABASE_URL` or `SIDEREAL_DATABASE_URL`
- **AND** `yq '[.jobs.e2e.steps[] | select(has("run")) | .run | select(test("DATABASE_URL"))] | length' .github/workflows/ci.yml` exits with status 0 and prints `0`, because no run command of the `e2e` job names `DATABASE_URL` or `SIDEREAL_DATABASE_URL`

#### Scenario: The fixture stops after a failure

- **WHEN** a reviewer runs `yq '(.jobs.server.steps[], .jobs.e2e.steps[]) | select(.run == "mise run db-down") | .if' .github/workflows/ci.yml`
- **THEN** the output is exactly two lines, each `always()`

### Requirement: The tool update workflow grants only the token access it needs

`mise-tool-updates.yml` SHALL grant its jobs `contents: read` and no other permission. Its only write access SHALL come from a GitHub App token that asks for `contents: write` and `pull-requests: write`, and for no other permission. The only repository secret it SHALL refer to is `DEPENDABOT_MERGE_APP_PRIVATE_KEY`.

#### Scenario: The workflow's own token can only read

- **WHEN** a reviewer runs `yq '[.permissions, .jobs[].permissions] | map(select(. != null))' .github/workflows/mise-tool-updates.yml`
- **THEN** the output lists only `contents: read`

#### Scenario: The App token asks for two permissions

- **WHEN** a reviewer runs `yq '.jobs[].steps[] | select(.uses == "actions/create-github-app-token*") | .with | with_entries(select(.key | test("^permission-")))' .github/workflows/mise-tool-updates.yml`
- **THEN** the output is exactly two entries: `permission-contents: write` and `permission-pull-requests: write`

#### Scenario: The workflow uses one secret

- **WHEN** a reviewer runs `grep -o 'secrets\.[A-Z_]*' .github/workflows/mise-tool-updates.yml | sort -u`
- **THEN** the output is exactly one line: `secrets.DEPENDABOT_MERGE_APP_PRIVATE_KEY`

### Requirement: The tool update workflow keeps the App key away from the updated tools

`mise-tool-updates.yml` SHALL run the tool update in a job named `update` and open the pull request in a separate job named `publish`, which runs only after `update` succeeds. Only `publish` SHALL refer to the App's client ID or private key. `publish` SHALL NOT install tools with mise or run a `mise` command, and SHALL read nothing from `update` except one patch file.

#### Scenario: Only the publish job holds the App credentials

- **WHEN** a reviewer runs `yq '.jobs | to_entries | map(select(.value | tostring | test("DEPENDABOT_MERGE_APP"))) | map(.key)' .github/workflows/mise-tool-updates.yml`
- **THEN** the output lists exactly one job: `publish`

#### Scenario: The publish job waits for the update job

- **WHEN** a reviewer runs `yq '.jobs.publish.needs' .github/workflows/mise-tool-updates.yml`
- **THEN** the output is `update`

#### Scenario: The publish job runs no updated tool

- **WHEN** a reviewer reads the steps of the `publish` job in `.github/workflows/mise-tool-updates.yml`
- **THEN** no step uses `jdx/mise-action`
- **AND** no step's `run` text invokes a `mise` command (such as `mise run`, `mise exec`, `mise install`, `mise upgrade` or `mise lock`)
- **AND** no expression in the job refers to `needs.update`

### Requirement: The tool update workflow publishes only the files an update may change

Before it creates the App token, the `publish` job SHALL check every path that the update changed. The allowed paths SHALL be `mise.toml`, `mise.lock`, `AGENTS.md`, and the files under `.agents/skills/` and `openspec/schemas/`. A changed path SHALL be a regular file, and the update SHALL NOT rename or copy a file. When any path fails the check, the job SHALL fail, SHALL print each refused path, SHALL leave the working tree unchanged, and SHALL open, update or push to no pull request.

#### Scenario: An update changes a workflow file

- **WHEN** the update job's patch changes `mise.lock` and `.github/workflows/ci.yml`
- **THEN** the `publish` job fails before its App token step
- **AND** its log names `.github/workflows/ci.yml`
- **AND** `mise.lock` in the publish job's working tree is unchanged

#### Scenario: An update adds a link under the skills folder

- **WHEN** the update job's patch creates `.agents/skills/link` as a symbolic link
- **THEN** the `publish` job fails before its App token step

#### Scenario: An update changes only allowed files

- **WHEN** the update job's patch changes `mise.lock`, `AGENTS.md` and a file under `.agents/skills/`
- **THEN** the `publish` job's working tree holds those changes before its App token step

#### Scenario: An update changes nothing

- **WHEN** the update job's patch is empty
- **THEN** the `publish` job's working tree is clean before its App token step
- **AND** the run opens no pull request

### Requirement: The server checks run when server or web code changes

A CI job named `server` SHALL run the server checks. The job lives in the workflow file `.github/workflows/ci.yml`. It SHALL run on every pull request, and on every push to `main`, that changes one of these files:

- any file under `server/`;
- any file under `web/`;
- `DESIGN.md` at the repo root;
- `.github/workflows/ci.yml`.

#### Scenario: A pull request changes Rust code

- **WHEN** a pull request changes a file under `server/crates/`
- **THEN** the `server` job runs on that pull request
- **AND** the job fails if `cargo clippy --all-targets -- -D warnings` reports a warning

#### Scenario: A pull request changes only web code

- **WHEN** a pull request changes files under `web/` only
- **THEN** the `server` job runs on that pull request

#### Scenario: A pull request changes only documentation

- **WHEN** a pull request changes files under `docs/` only
- **THEN** GitHub does not run the `server` job on that pull request

#### Scenario: A merge to main changes Rust code

- **WHEN** a commit that changes a file under `server/crates/` is pushed to `main`
- **THEN** the `server` job runs on that push

#### Scenario: The old workflow names are gone

- **WHEN** a reviewer lists `.github/workflows/`
- **THEN** `ci.yml` exists
- **AND** neither `v2.yml` nor `backend-rs.yml` exists

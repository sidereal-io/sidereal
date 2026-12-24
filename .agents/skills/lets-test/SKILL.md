---
name: lets-test
description: Write a planned change's failing tests from its specs and contracts, and for a bug a failing reproduction from its bug report, before the code exists, and commit them in one test commit. Use when lets-go runs the test step, before the code round, or a dispute round about one of those tests. It never writes the code the tests check. To build the code, use lets-build; to start an issue, use lets-go.
---

# Let's test

Write the failing tests for one planned change, on its branch. This is
the test step. `lets-go` runs it in a session of its own, after the
contracts round has committed the change's shared contracts, when the
change needs one, and before the code round builds the code. The code
round then makes these tests pass, and never edits them.

When the change is a bug, you also write a failing test that reproduces
the bug from its bug report, before anyone fixes it. This holds on every
schema, and with or without a contracts round.

When the code round thinks one of these tests is wrong, `lets-go` runs
this skill again, in a dispute round: a session that settles that one
test from the specs. The prompt then holds a `## Dispute` section, and
[Settle a disputed test](#settle-a-disputed-test) says what to do.

You write tests only. The tests come from the change's specs, its
public contracts and, for a bug, its bug report, never from the code.
Run every command below from the
repo root. In this skill, `<name>` is the current branch, which is also
the change's name.

Write your commit message and your report for the code round, which has
none of this session's context.

## Find where you are

Make these checks in this order, before you write anything. When one
fails, write nothing, commit nothing, and stop with a `failed` report
whose reason names the check that failed. When the prompt holds a
`## Dispute` section, make checks 1 to 3 only, then the dispute round's
check below.

1. Find the default branch:
   `gh repo view --json defaultBranchRef --jq .defaultBranchRef.name`.
   Run `git branch --show-current`. When the current branch is the
   default branch, stop: the reason names the default branch.
2. `openspec/changes/<name>/` exists. When it does not, stop: the
   reason says the branch has no change folder.
3. Run `lets go records <name>`. When it exits non-zero, show its
   stderr and stop: the reason says the records cannot be read.
4. In that output, `done` maps `test` to `false`. When it maps `test`
   to `true`, stop: the reason says `lets go records` maps `test` to
   `true`, so the test step is not due. It already ran since the last
   contracts round, or since the plan last changed when no contracts
   round is on record; a task is already ticked; the change needs no
   test step; or every task is ticked.
5. In that output, the `build-contracts` record is not `null`, or
   `done` maps `build-contracts` to `true`. When the record is `null`
   and `done` maps `build-contracts` to `false`, stop: the reason says
   the `build-contracts` record is `null`, so the contracts round is due
   and has not run.

When the `build-contracts` record is not `null`, its `commit` is the
contracts commit, `<contracts>` below. When it is `null`, the change
needs no contracts round, as for a bug whose fix changes no spec: it has
no contracts commit, and you read none. Use no rule of your own to find
the contracts commit or to decide whether the step is due:
`lets go records` decides both.

**In a dispute round,** the prompt holds a `## Dispute` section. After
checks 1 to 3, make neither check 4 nor check 5: the test step has
already run, so `done` maps `test` to `true`. Instead, check that the
`test` record in the output is not `null`. When it is `null`, write
nothing and stop with a `failed` report: the reason says the `test`
record is `null`, so no test step is on record to dispute. Otherwise,
its `commit` is the test commit, `<test>`, and the `build-contracts`
record's `commit`, when that record is not `null`, is `<contracts>`.
Go on to
[Settle a disputed test](#settle-a-disputed-test).

## Read the bug report

Read the change's `.openspec.yaml`. When it holds the line
`issue_kind: Bug`, once trailing spaces and tabs are removed, the change
is a bug, and you reproduce it. Any other `issue_kind` line, or none,
means no reproduction: skip to [What to read](#what-to-read).

For a bug:

1. Take the issue's key, `<i>`, from the `Key:` line of the step
   prompt. When the prompt has none, run `lets backlog find <name>`.
   Of the issues in its `issues` field, keep the one whose title starts
   with `<name> — `. Its `key` field is `<i>`. When none or several
   match, commit nothing and stop with a `failed` report whose reason
   says that no issue matched.
2. Run `lets backlog item <i>`. When it prints an `error` field, commit
   nothing and stop with a `failed` report whose reason holds its
   `message` field.
3. Keep the `label` field, such as `#412`, to name the bug in your
   commit and your report. Read the bug report in the `body` field:
   - **How to reproduce:** the steps your test follows;
   - **Actual:** what happens today, which your test must catch;
   - **Expected:** what should happen, which your test expects;
   - **Relevant code:** where to call, the boundary your test runs.

Never read the issue's comments. They hold discussion, not the bug
report, and may carry a guess at the fix.

## What to read

You may read only these:

- the change's delta specs, each `spec.md` under
  `openspec/changes/<name>/specs/`, and the main spec under
  `openspec/specs/` that each one changes;
- the contracts commit, with `git show <contracts>`, and the current
  text of each file that commit changes, when the `build-contracts`
  record names one;
- for a bug, the issue body: the `body` field that
  `lets backlog item <i>` prints;
- the project's tests, test helpers and fixtures;
- what you need to run the tests and to call the boundaries the specs
  or the issue name: the test-runner configuration, package manifests, the project's
  instructions (`AGENTS.md` and `CLAUDE.md`), command usage and help
  text, and the source files that declare those boundaries;
- the change's `.openspec.yaml`, `openspec/config.yaml`, and the
  glossaries that apply to the change.

Never read these:

- the change's `design.md`, `tasks.md`, `brainstorm.md` or
  `proposal.md`;
- any other file under `openspec/changes/<name>/` outside `specs/` and
  `.openspec.yaml`, such as `adr.md`;
- the pull request's body;
- the issue's comments.

They say how the plan means to build the change. Your tests check what
the specs and the bug report say it must do, so a mistake in the plan
cannot reach them.

Take each expected value in a test from a spec's requirement or
scenario, or, for a reproduction, from the issue's **Expected** line,
never from code. When a scenario says a command prints
`{"commit":"9c0ffee","date":"2026-12-12"}`, expect exactly that, even
when the current code prints something else. You may read source files
to learn how to call a boundary; they never tell you what it must
return.

## What to test

Write black-box and invariant tests at the change's public boundaries,
with the `lets-verify-contracts` skill's Phase 2 rules, for:

- each requirement under `## ADDED Requirements` in the change's delta
  specs;
- each scenario of a requirement under `## MODIFIED Requirements` that
  the main spec's requirement of the same name does not hold, or holds
  with other text. Compare the two to find them;
- each requirement under `## REMOVED Requirements`, with a test that its
  behavior is gone, as [Test a removed requirement](#test-a-removed-requirement)
  says.

Give no new test to a scenario that a MODIFIED requirement carries
unchanged. Give no test to a requirement under
`## RENAMED Requirements`. A MODIFIED requirement with no new or changed
scenario gets no test: name it under `No test:`, with that reason. A
requirement about wording gets no test either, as
[Name each requirement about wording](#name-each-requirement-about-wording)
says.

For a bug, also write at least one black-box test that reproduces it, at
the boundary that **Relevant code** names. Build it from **How to
reproduce** and **Actual**, and expect what **Expected** says. When the
change's delta specs also add, change or remove requirements, test them
as above: the reproduction goes in the same commit.

When no automated test can reproduce the bug, for example because it is
wording in a skill that no test reads, give the bug no test and change
no source file. Name it under `No test:`, with the reason. The code
round then fixes it as the apply instruction says.

Then [rewrite the existing tests of old behavior](#rewrite-the-existing-tests-of-old-behavior).

Run your tests, the rewritten ones included. Each must fail because the
behavior it checks is missing, or, for a removed requirement, because
the behavior is still there:

- A test that passes before the code exists is wrong. Rewrite it until
  it fails for that reason.
- When the behavior turns out to exist already, or a removed
  requirement's behavior turns out to be gone already, commit nothing
  and stop with a `failed` report whose reason names the requirement and
  the test. The plan assumed the code still had to change, so the plan
  needs a look before anyone builds on it.
- A reproduction that does not follow **How to reproduce** and passes
  is a wrong test: rewrite it. When one that follows **How to
  reproduce** passes on today's code, the bug does not reproduce:
  commit nothing and stop with a `failed` report whose reason names the
  bug by its `label` field and names the test. The bug report needs a
  look before anyone fixes it.

### Test a removed requirement

For each requirement under `## REMOVED Requirements`:

1. Read the requirement of the same name in the main spec, under
   `openspec/specs/`, with its scenarios. They say what behavior the
   change takes away.
2. Read the delta's **Reason** and **Migration** for that requirement.
   They say what replaces the behavior, if anything.
3. Write a test that checks the behavior is gone. Take its expected
   values from that main spec requirement and its scenarios, and from
   the **Reason** and **Migration**, never from code. For example, when
   the removed requirement says `lets go --help` names `questions`, the
   test checks that `lets go --help` does not name `questions`.
4. Pair each check that something is absent with a check that the
   boundary still runs: the command exits as the specs say, or the
   output holds a part that stays. A test of "the output does not name
   X" must not pass on an empty output or a crash.

The test fails while the project still has the behavior. When it passes
before any code changes, the behavior is already gone: commit nothing,
and stop with a `failed` report whose reason names the requirement and
the test.

### Rewrite the existing tests of old behavior

Search the project's tests for each test that asserts behavior a
MODIFIED requirement changes or a REMOVED requirement takes away. For
example, when a MODIFIED requirement changes the output of a command
from seven keys to nine, find each test that expects seven keys.

In your one `test:` commit, rewrite each such test to check the new
behavior, or that the old behavior is gone, so it fails until the code
changes. Never delete it and never skip it: a deleted test leaves no
failing test, and the code round cannot tell a deleted test from a lost
one. A rewritten test counts as one of your tests, which the code round
never changes. Name it on the `Tested:` line of the requirement it
checks.

### Name each requirement about wording

A requirement is about wording that no test can check only when its
scenarios describe how a document or a skill reads to a person, and
name no output and no exact text that a test can observe. For example,
a scenario that says the README's `lets-go` section names the test step
between the contracts round and the code round, and quotes no text, is
about wording.

A requirement with a scenario that names exact text a file must hold,
or must not hold, is not about wording. Write a test that reads the file
and checks for that text.

Give a requirement about wording no test, whether it is ADDED, MODIFIED
or REMOVED. Name it on its own `- ` line under `No test:`, with a reason
that starts `about wording that no test can check`. The code round looks
for exactly that text: it writes no test for such a requirement, and
writes one for every other requirement under `No test:`.

## What to change

Add or change only test files, test helpers and fixtures. Never delete
or skip an existing test. Never change:

- source code, including the contracts the contracts commit holds;
- the specs, `tasks.md`, or any other path under
  `openspec/changes/<name>/`;
- any path under `docs/decisions/`.

A change to the plan voids this step's record and the contracts round's.

When a test calls an entry point that the contracts commit declares as
a stub, such as one that throws "not implemented", leave the entry
point as it is: the test fails on it, as it should.

When you cannot test a requirement because a contract it needs is
missing, such as no declared way for a test to run a new command, give
that requirement no test and leave the code as it is. Name the
requirement and the missing contract under `No test:`. The code round
then writes that requirement's test itself.

## Commit

1. Make exactly one commit, of type `test:`, that holds all your
   tests while they fail. Its message holds, in this order:
   - the subject line;
   - a paragraph whose first line is `Tested:`, with one `- ` line for
     each requirement you gave a test: the capability, the
     requirement's name, and the names of its tests with their files,
     the existing tests you rewrote included. For a bug you reproduced,
     add one line that starts `- bug`, then the bug's label, such as
     `- bug #412:`, and names the reproduction's tests with their files;
   - a paragraph whose first line is `No test:`, with one `- ` line for
     each requirement under `## ADDED Requirements`,
     `## MODIFIED Requirements` or `## REMOVED Requirements` that you
     gave no test: the capability, the requirement's name, and the
     reason. For a requirement about wording, the reason starts
     `about wording that no test can check`. For a bug no automated
     test can reproduce, add one line that starts `- bug`, then the
     bug's label, and gives the reason;
   - the trailer block, the message's last paragraph: `Lets-Step: test`,
     beside the `Co-Authored-By` line from the prompt's `## Author`
     section when the prompt has one.

   Leave out a paragraph that would have no line. The code round reads
   `Tested:` to know which requirements and which bug already have
   tests, so use each requirement's name exactly as its spec writes it,
   and the bug's label exactly as the `label` field gives it.
2. When you give no requirement and no bug a test, still make the one
   commit, with `git commit --allow-empty`, so the step has a record.
   Its message has only the `No test:` paragraph and the trailer block.
3. When a commit hook refuses the commit, for example because it runs
   the tests and they fail, stop with a `failed` report whose reason
   names the hook. Never bypass a hook, for example with `--no-verify`.
4. Do not push. Stop with a `done` report whose evidence names the
   commit.

A test commit's message:

```text
test: add the failing tests for test-writer-step

Tested:
- go-records, Test's record is the newest test commit after the contracts commit: tests/go/records.test.ts "the test record: a test commit", "the test record: no contracts record"

No test:
- lets-go, The README names the test step and lets-test: about wording that no test can check, how README.md's lets-go section reads

Lets-Step: test
Co-Authored-By: gpt/gpt-6-luna
```

A bug's test commit, on a change with no delta spec:

```text
test: reproduce #412 for lets-go-bug

Tested:
- bug #412: tests/go/records.test.ts "records: a bug with no delta spec"

Lets-Step: test
Co-Authored-By: gpt/gpt-6-luna
```

## Settle a disputed test

Read this when the prompt holds a `## Dispute` section. The build step
disputes one of the test step's tests, and this session is the dispute
round for that test. The section holds the build agent's question: the
test and its file, the requirement, the spec scenario, the line of the
spec it reads, its evidence, and the change it would make. Your job is
to decide, from the specs and the contracts alone, whether the test is
right.

### What the round reads

You may read what [What to read](#what-to-read) allows, and also:

- the `## Dispute` section;
- the disputed test, helper or fixture, as it stands at `HEAD`.

Where [What to read](#what-to-read) allows the current text of each
file that the contracts commit changes, read those files only as they
stand at the contracts commit: `git show <contracts>:<file>`. By now
they hold the build agent's code. Never read what that section
forbids.

### How to decide

Decide only from the requirements and scenarios of the change's delta
specs and the main specs they change, and from the contracts. Give no
weight to any part of the build agent's evidence that comes from the
code written after the test commit, or from the plan. When the dispute
says the code prints `plan` and a scenario expects `planned`, the test
that expects `planned` is right.

Change only tests, helpers and fixtures, as
[What to change](#what-to-change) says, and of those only the disputed
one.

### End the round

End with a `done` report whose first evidence line is one of the three
below. Never end with a `needs-input` report, whatever the prompt's
`## Questions` section says about one: `lets-go` puts the dispute to
the user after the round when it needs to.

- **`test changed: commit <sha>`:** the specs show that the test is
  wrong. Change only the disputed test, helper or fixture, so that it
  matches the specs, in exactly one commit. `<sha>` is that commit. Its
  message:
  - starts `test:`;
  - names the test, its file, and the spec line it now matches;
  - holds the `Co-Authored-By` line from the prompt's `## Author`
    section in its trailer block, when the prompt has one;
  - carries no `Lets-Step: test` trailer, so that the `test` record
    still names the test step's commit. The code round reads that
    commit's `Tested:` paragraph.

  The changed test need not fail.
- **`test kept: <reason>`:** the specs show that the test is right.
  Commit nothing. `<reason>` quotes or names the requirement or the
  scenario that the test matches.
- **`gap in the specs: <note>`:** the requirements and scenarios do not
  settle what the test should expect. Commit nothing, and change no
  spec. `<note>` names the requirement and says what the specs leave
  open. The user then answers the build agent's question, with your
  note beside it.

When a commit hook refuses the commit, stop with a `failed` report that
names the hook. Never bypass the hook. Do not push.

A dispute round's commit message:

```text
test: expect the plan key in records print the plan key

The test `records print the plan key` in tests/go/records.test.ts
expected `planned`. The scenario *A plan commit* of *Records name each
step* says "THEN the record's key is `plan`", so it now expects `plan`.

Co-Authored-By: gpt/gpt-6-luna
```

Its report:

````text
```step-report
outcome: done
evidence:
  - "test changed: commit 4d5e6f7"
```
````

## Rules

- Test only. Never write the code the tests check, and never claim,
  plan, build, review or finish a change.
- One change per run, and one commit. A dispute round makes at most
  one commit, and only for `test changed: commit <sha>`.
- Git reads trailers only from the message's last paragraph, after a
  blank line. `lets go records` finds this step's commit by its
  `Lets-Step: test` trailer there, and the `Co-Authored-By` line credits
  the model that wrote the tests. A dispute round's commit never carries
  that trailer.

---
name: lets-build
description: Build one planned change in an OpenSpec project, on the change's branch. Runs openspec-apply-change: contracts first, then failing tests, then the code. Stops when every task is ticked. Use when lets-go runs the build step, or when someone asks to build or carry on building the planned change on the current branch. To start an issue or the next story, use lets-go.
---

# Let's build

Build one planned change, on its branch. This is the build step.
`lets-go` claims the issue and plans it first, and `lets-review-build`
reviews and finishes the change afterward. Run every command below from the
repo root.

In progress and stop messages, name the state, what is unfinished and the
next action.

## Find where you are

1. Find the default branch:
   `gh repo view --json defaultBranchRef --jq .defaultBranchRef.name`.
2. Run `git branch --show-current`.
3. If the branch has a folder `openspec/changes/<branch>/`, read its state:
   `openspec instructions apply --change <branch> --json`.
   If the command fails, or prints no JSON object with a `state`, show
   what it printed, and stop. Do not guess a state or retry.
4. Use the table from top to bottom. Follow the first matching row;
   later rows do not override it:

| The current branch | `state` | Do |
|---|---|---|
| is the default branch | — | Say that `lets-go` starts an issue, and stop. |
| has a change folder | `ready` | When the prompt says `in its contracts round`, [The contracts round](#the-contracts-round). Otherwise, [Apply](#apply). |
| has a change folder | `blocked` | Say that the plan is not finished: run the `lets-plan` skill. Stop. |
| has a change folder | `all_done` | Say that every task is ticked, and that the `lets-review-build` skill finishes the change. Stop. |
| has a change folder | anything else | Show the user the CLI's `instruction`, and stop. When `instruction` is absent or unusable, show the full output instead. |
| has an archived folder whose whole name is `<date>-<branch>` in `openspec/changes/archive/` | — | Say the change is archived, and that its pull request shows whether it is ready. Stop. |
| anything else | — | Say that `lets-plan` plans a claimed change on its branch, and that `lets-go` starts an issue. Stop. |

## Apply

Follow these steps for any prompt that does not say
`in its contracts round`.

1. Run `lets go records <branch>` from the repo root. When it exits
   non-zero, show its stderr, build nothing, and stop.
2. Read the `build-contracts` record in its output. When the record is
   `null`, the branch holds no contracts round of this change: skip
   step 3 and go to step 4. A test step can still have run, as for a
   bug whose fix changes no spec. When the `test` record is not `null`,
   `tasks.md` has a `## Deviations Ledger` heading and no task is ticked
   yet, your first commit that ticks a task still copies the notes of
   the `test:` commits after the test commit under that heading, as
   item 2 of step 3's list says.
3. When the record is not `null`, a contracts round ran. The record's
   `commit` is the contracts commit, `<commit>` below, and the contracts
   it holds are already committed. When the `test` record in the same
   output is not `null`, its `commit` is the test commit, `<test>`
   below. Run
   `git diff --quiet <commit> HEAD -- openspec/changes/<branch>/tasks.md`
   to see whether `tasks.md` changed since that commit:
   - **Exit 0, unchanged:** hand off from the contracts round. Your
     first commit that ticks a task also ticks each shared-contracts
     task whose contracts are committed, with its evidence on the same
     line. When `tasks.md` has a `## Deviations Ledger` heading, that
     commit also copies notes under that heading, in this order:
     1. each `- ` line of the `Deviations Ledger:` paragraph of the
        contracts commit's message (`git log -1 --format=%B <commit>`);
     2. when there is a `<test>`, each `- ` line of the
        `Deviations Ledger:` paragraph of every commit in
        `git log --reverse --format=%H <test>..HEAD` whose subject
        starts `test:`, oldest first. These are the notes of
        [Act on the user's answer](#act-on-the-users-answer). Run
        this command when you make the ticking commit, not now, so
        that it finds the `test:` commits that step 4 makes too.

     When `tasks.md` has no such heading, add none and copy nothing:
     the notes stay in the commit messages.
   - **Exit 1, changed:** a later commit changed `tasks.md`, such as an
     earlier session's hand-off. Copy no note. Your first commit that
     ticks a task still ticks each shared-contracts task whose contracts
     are committed and that is not yet ticked.
   - **Any other exit:** show its stderr, build nothing, and stop.

   Either way, tick a shared-contracts task only in your first commit
   that ticks a task, never in Phase 1 as the apply instruction says,
   and commit no edit to `tasks.md` before it. When every pending task
   is a shared-contracts task, that commit is a commit of its own.
4. Read the `test` record in the same output, whether or not the
   `build-contracts` record is `null`. When it is `null`, no test step
   ran since the contracts round, or since the plan last changed when
   no contracts round is on record: go to step 5 and build as the apply
   instruction says. When it is not `null`, a test writer
   has committed failing tests for this change. The record's `commit`
   is the test commit, `<test>`, as step 3 says. Read its message with
   `git log -1 --format=%B <test>`, and its full diff with
   `git show --format= <test>`. The diff shows each test, helper and
   fixture it adds or changes, even in a file that also holds the
   project's own.

   The test writer's tests are each test that the message's `Tested:`
   paragraph names, the reproduction of a bug among them, and every
   test, helper and fixture that the test commit adds or changes. A
   line of `Tested:` that starts `- bug`, such as
   `- bug #412: tests/go/records.test.ts "records: a bug with no delta spec"`,
   names a bug's reproduction: a failing test that shows the bug before
   its fix. A wording requirement is one that a `- ` line
   of the message's `No test:` paragraph names with a reason that starts
   `about wording that no test can check`: the test writer found that
   no test can check how it reads. A `No test:` line that starts
   `- bug` names a bug that no automated test can reproduce: fix it as
   the apply instruction says. Any other `No test:` line, such as
   one for a missing contract, names a requirement that still needs a
   test from you. Build with these overrides of the apply instruction:
   - **Phase 2:** write no test for a requirement that the `Tested:`
     paragraph names, or for a wording requirement, and no reproduction
     of a bug that a `- bug` line of that paragraph names. Write failing
     tests, as the apply instruction says, for every other requirement
     that the pending tasks build, such as one that a `No test:` line
     names with another reason, and ask nothing about it. You may add
     them to the same files as the test writer's tests.
     The one exception is a requirement with new, changed or removed
     behavior that the test commit names in neither its `Tested:` nor its
     `No test:` paragraph. Write no test for it yet: ask the user
     whether to write one, as
     [Ask the user about a test writer's test](#ask-the-user-about-a-test-writers-test)
     says, unless an earlier answer already settled it, as that
     section says.
   - **Keep their tests:** never change, delete, skip or weaken a test,
     helper or fixture of the test writer's on your own judgment.
     Change one only as the user's answer to your question says. The
     apply instruction's rule for fixing a mistake in a Phase 2 test
     applies only to your own tests. When one of their tests fails,
     change the code until it passes.
   - **A test you think is wrong:** change nothing in it, and ask, as
     [Ask the user about a test writer's test](#ask-the-user-about-a-test-writers-test)
     says. In a `lets-go` step, the first dispute of a test goes to the
     test writer, in a dispute round, before the user is asked, as
     [Mark a first dispute](#mark-a-first-dispute) says.
   - **Ticks:** match the task's requirements to the `Tested:` lines by
     name.
     - A task that builds a requirement the `Tested:` paragraph names:
       tick it only when, after the task's code, the test writer's
       tests for the requirements the task builds pass, and your own
       tests for its other requirements pass too.
     - A task that builds no requirement the `Tested:` paragraph names,
       such as one that only edits a document for a wording
       requirement: tick it when, after the task's code, its planned
       verify command passes, and your own tests for its requirements,
       if you wrote any, pass too. Give the command as its evidence.
   - **Coverage:** in the requirement-coverage check at the end of each
     task, and in the integration task's check that every requirement
     has a test, skip each wording requirement, and count the test
     writer's tests. Count as covered, too, a requirement
     that a Deviations Ledger note says the user chose to leave
     untested. The note may be under `## Deviations Ledger` in
     `tasks.md`, or a `- ` line of the `Deviations Ledger:` paragraph
     of a commit after `<test>` whose message starts `test:`.
   - **A bug's fix:** fix the bug until its reproduction passes. Tick
     the task that fixes the bug only when the reproduction that its
     `- bug` line names passes, and tick the integration task only when
     every such reproduction passes.

   When the prompt ends with a `## Answers` section, act on its answers
   to questions about a test writer's test before you build, as
   [Act on the user's answer](#act-on-the-users-answer) says. Answers to
   the build's other questions, such as an unexpected blocker, follow
   the apply instruction, not that section.
5. Invoke the `openspec-apply-change` skill for the change `<branch>`.
   The schema's apply instruction builds the change with the
   `lets-verify-contracts` skill: every task's contracts first, then
   every task's failing tests, then the code, task by task, with the
   overrides of step 4 when a test step ran. When every task is
   ticked, stop, and say that the `lets-review-build` skill
   finishes the change.

### Ask the user about a test writer's test

Read this when a test step ran and you need the user's decision in one
of two cases. Ask one question for each test or requirement, and change
nothing it is about before the answer.

- **A disputed test:** you think a test, helper or fixture of the test
  writer's is wrong. Change nothing in it. The question names the test
  and its file, the requirement the test checks, and the spec scenario
  you read the test against. It quotes the line of the spec that you
  read, gives your evidence that the test does not match that line, and
  names the exact change you would make to the test. Then a bare yes is
  enough for the resumed build to act on. Say
  what each answer leads to: yes approves that exact change, an answer
  may name another change instead, and no keeps the test while you
  change the code until it passes.
- **An unnamed requirement:** a requirement with new, changed or
  removed behavior that the pending tasks build, and that the test commit names
  in neither its `Tested:` nor its `No test:` paragraph. Write no test
  for it. The question names the requirement and its spec scenarios,
  and asks whether to write a test for it. Say that yes means you write
  a failing test as your own, and no means you write none and record
  that the user chose to leave it untested. Ask this before you build,
  when you first read the test commit. Do not ask when the answer is
  already settled: a Deviations Ledger note, in `tasks.md` or in a
  commit after `<test>` whose message starts `test:`, says the user
  chose to leave it untested, or a test of your own for it is already
  committed after `<test>`.

A requirement that the `No test:` paragraph names is no unnamed
requirement: write your own failing test for it, unless it is a wording
requirement, and ask nothing.

For example:

```text
The test writer's test `records print the plan key` in
tests/go/records.test.ts expects the key `planned`. The scenario
*A plan commit* of the requirement *Records name each step* says:
"THEN the record's key is `plan`". The test asserts
`assert.equal(record.key, 'planned')`, and no scenario names
`planned`. May I change `planned` to `plan` in that test, and nothing
else? Yes approves that change. No keeps the test, and I change the
code until it passes. You may also name another change.
```

```text
The requirement *Records print as JSON*, with the scenarios *One
record* and *No records*, adds behavior that the test commit names in
neither its Tested: nor its No test: paragraph. Should I write a test
for it? Yes: I write a failing test as my own. No: I write none, and a
Deviations Ledger note records that you chose to leave it untested.
```

Give each question no recommendation. Whether a test writer's test
changes, and whether a requirement goes untested, is the user's
decision, and a question with no recommendation reaches the user at
either question mode of `lets-go`.

How you ask depends on where you run:

- **In a `lets-go` step:** stop with a `needs-input` report that lists
  every such question, as the prompt's *Questions* section says. Mark a
  question about a disputed test that has had no dispute round, as
  [Mark a first dispute](#mark-a-first-dispute) says.
- **Run alone, outside `lets-go`:** ask the user the same questions in
  this session, and wait for the answers. No dispute round runs outside
  `lets-go`, so the user answers every disputed test.

Before you stop with a `needs-input` report, discard your uncommitted
edits for the task you have not finished: restore each file you changed
with `git restore --staged --worktree -- <path>`, and delete each file
you added. Then `git status --short` must list no path outside
`.workspace/`, so that `lets-go` finds a clean tree when it resumes the
step. The resumed build writes that task's code again.

### Mark a first dispute

Read this in a `lets-go` step, for each question about a disputed test.
`lets-go` sends the first dispute of each test back to the test writer,
in a dispute round, before the user is asked. The test writer settles
it from the specs and the contracts alone: it changes the test, keeps
it with a reason, or finds a gap in the specs. Its outcome comes back in the
`## Answers` section of the resumed build, as
[Act on the user's answer](#act-on-the-users-answer) says.

1. Look in the prompt's `## Answers` section for a pair about the same
   test in the same file. The test has had its dispute round when that
   pair's answer ends with
   `(the test writer settled this in a dispute round; the user did not decide)`,
   or its question holds `The test writer found a gap in the specs:`.
2. **No round yet:** give the question a `dispute` key: a mapping whose
   `test` is the test's name and whose `file` is the test's file. Give
   it no recommendation, as for every disputed test.
3. **The round already ran:** give the question no `dispute` key. Name
   the round's outcome in it: the commit that changed the test, the test
   writer's reason for keeping it, or the test writer's note on the gap.
   That question goes to the user.

Never give a `dispute` key to a question about an unnamed requirement:
it goes to the user, not to the test writer.

A first dispute in the report:

```yaml
questions:
  - question: >-
      The test writer's test `records print the plan key` in
      tests/go/records.test.ts expects the key `planned`. ...
    dispute:
      test: records print the plan key
      file: tests/go/records.test.ts
```

### Act on the user's answer

Read this when the user has answered a question from
[Ask the user about a test writer's test](#ask-the-user-about-a-test-writers-test):
in this session, or in the `## Answers` section at the end of a resumed
build's prompt. Go through every answer before you build further.

The `## Answers` section keeps the answers of earlier rounds too. Act
on each answer only once: skip an answer that a commit in
`git log <test>..HEAD` whose message starts `test:` already records.

First, look for an answer from a dispute round. An answer that ends
with
`(the test writer settled this in a dispute round; the user did not decide)`
is the outcome of the round that `lets-go` ran for your first dispute
of that test: the test writer, not the user, settled the question,
from the specs. The answer names the commit in which the test writer
changed the test, or its reason for keeping it. For such an answer:

- Change no test, helper or fixture of the test writer's, and make no
  commit for the answer.
- Build the code until the test, as it stands at `HEAD`, passes.
- When you still think the test is wrong, ask again, as
  [Ask the user about a test writer's test](#ask-the-user-about-a-test-writers-test)
  says, with no `dispute` key. Name the round's outcome in the
  question, as [Mark a first dispute](#mark-a-first-dispute) says.
  That question goes to the user.

An answer to a question that holds
`The test writer found a gap in the specs:` is the user's own answer,
given after the round. Act on it as the table below says.

Next, look for an answer that `lets-go` accepted for the user. An
answer to a question about a disputed test or an unnamed requirement
that ends with
`(lets-go accepted the step's recommendation; the user did not decide)`
means `lets-go` answered a question that only the user may answer. The
marker on an answer to any other build question is no such case:
`lets-go` may accept those. Nor is the dispute round's marker above:
this rule never applies to it.
Change no test, write no test, and make no commit. Do not ask the
question again: `lets-go` stops a step that asks a settled question.
Stop with a `failed` report whose reason names the test or the
requirement, says that the user did not decide the question, and tells
the user to remove that question's pair from the build step's answers
file in `.workspace/lets-go/` before running `lets-go` again. For
example:

```text
The answer about the test writer's test `records print the plan key`
was accepted by lets-go, not given by the user, so I changed no test.
Remove that question's pair from the build step's answers file in
.workspace/lets-go/, then run lets-go again.
```

Otherwise, act on each answer as the table says:

| The question is about | The answer | Do |
|---|---|---|
| a disputed test | yes | Make exactly the change the question named, and no other. |
| a disputed test | names another change | Make that change instead, and no other. |
| a disputed test | no | Keep the test as it is. Change the code until it passes. |
| an unnamed requirement | yes | Write a failing test for it in Phase 2, as your own test. |
| an unnamed requirement | no | Write no test for it. Record a Deviations Ledger note that the user chose to leave it untested. |

Make each approved change to a test writer's test, and record each no
about an unnamed requirement, in a commit of its own:

- Its message starts `test:`.
- It changes only that test, helper or fixture, and `tasks.md` when the
  note goes there.
- It records a Deviations Ledger note that names the test or the
  requirement, the answer, and that the user decided it. The note goes
  where [Where a test commit's note goes](#where-a-test-commits-note-goes)
  says.
- It carries no `Lets-Step: test` trailer, so that the `test` record
  still names the test writer's commit. Keep the `Co-Authored-By` line,
  as [Rules](#rules) says.
- For a no about an unnamed requirement whose note goes in the message,
  the commit changes no file: make it with `git commit --allow-empty`.

### Where a test commit's note goes

A `test:` commit from [Act on the user's answer](#act-on-the-users-answer)
puts its Deviations Ledger note where no edit to `tasks.md` comes
before the first tick. Before that tick, `lets go records` reads an
edit to `tasks.md` as a change to the plan, which voids the contracts
and test records. Use the first case that fits:

1. **`tasks.md` has no `## Deviations Ledger` heading:** put the note
   in the commit's message, as in case 2. No commit adds the heading or
   copies the note.
2. **No task is ticked yet:** the commit changes no line of `tasks.md`.
   Its message holds the note in a paragraph whose first line is
   `Deviations Ledger:` and whose other lines each start `- `, before
   the trailer block. Keep each note to one line, because only the
   `- ` lines are copied. Your first commit that ticks a task copies it
   under `## Deviations Ledger`, as step 3 says.
3. **A task is already ticked:** the commit adds the note under
   `## Deviations Ledger` in `tasks.md` itself.

A `test:` commit's message before the first tick, with one note:

```text
test: change the plan key the records test expects

The user approved changing `planned` to `plan` in the test writer's
test `records print the plan key`.

Deviations Ledger:
- records print the plan key: the user approved `planned` to `plan`.

Co-Authored-By: claude/claude-opus-5-5
```

## The contracts round

Follow these steps only when the prompt says `in its contracts round`.
`lets-go` runs this round in a session of its own, before the code
round, for a change whose delta specs add, change or remove a
requirement. It overrides two rules of the apply instruction, for this
round only: the shared-contracts tick in Phase 1, and that a phase that
changes no file makes no commit.

1. Invoke the `openspec-apply-change` skill for the change `<branch>`,
   but do only Phase 1, Constrain, of the `lets-verify-contracts`
   skill, for the pending tasks only. Write no test and no code.
2. In this round, tick no task, not even a shared-contracts task, and
   change nothing under `openspec/changes/<branch>/` or
   `docs/decisions/`. The delta specs are already contracts, and a
   change there changes the plan, which voids this round's record.
3. Make exactly one commit, of its real type. Put
   `Lets-Step: build-contracts` in its trailer block, the message's last
   paragraph, beside the `Co-Authored-By` line from the prompt's
   `## Author` section. When Phase 1 changes no file, make it with
   `git commit --allow-empty`, as `chore:`, with a message that says the
   specs are the only contracts.
4. Put each Deviations Ledger note in that commit's message, never in
   `tasks.md`: a paragraph whose first line is `Deviations Ledger:` and
   whose other lines each start `- `, before the trailer block. The code
   round copies the notes into `tasks.md`.
5. Do not push. Stop with a `done` report whose evidence names the
   commit.

A contracts commit's message, with one note:

```text
feat: add the shared contracts for the records command

Types, signatures and usage text only. No task is ticked.

Deviations Ledger:
- The record type is named StepRecord, as records.ts names the others.

Lets-Step: build-contracts
Co-Authored-By: claude/claude-opus-5-5
```

## Rules

- Build only. Never claim, plan, review or finish a change.
- Never write code or an artifact outside the skills you invoke.
- One change per run.
- When the prompt has an `## Author` section, put its `Co-Authored-By`
  line in the trailer block of every commit this step makes: the
  message's last paragraph, after a blank line, with any other
  trailers. Git reads trailers only from that paragraph, and review
  build reads this one to find the code's model family.

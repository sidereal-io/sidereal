---
name: lets-go
description: Use when the user wants a story, bug or chore, or an idea in words, built end to end to a pull request ready for review; wants the next story; wants to carry on the change on the current branch; says lets-go; or runs it again after a run stopped. It runs each step in a fresh session.
---

# Let's go

Take one story, bug or chore to a pull request ready for review, in one
run. Start from its issue number, from an idea in words, or from
nothing, which takes the next ready issue. The run claims the issue in
this session. Then each [step](references/terms.md#step) runs in a
fresh session: shape when the issue needs it, then plan, review plan,
build and review build. `lets-minimal` skips review plan. When the
change's delta specs add, change or remove a requirement, build first
runs a contracts round, build contracts, in a fresh session of its own,
then the rest of the build in another. For the same changes, and only
while no task is ticked, the test step runs between the two, in a fresh
session too: it commits failing tests from the specs and
the contracts, and the code round makes them pass. The test step also
runs for a change whose issue's Kind is Bug, as `lets go records`
decides, even when there is no contracts round: it commits a failing
test that reproduces the bug from its bug report, and the code round
fixes the bug until that test passes. An idea too
large for one issue runs discovery in the shape step, and the run builds
every story discovery files, as an epic run on the parent. A step never
asks the user: it ends with a
[step report](references/terms.md#step-report). This session answers
the step's questions or asks the user, as the
[question mode](references/terms.md#question-mode) says.
"You" is the agent that runs this skill, and "the user" is the person
who asked for the run. Run every command below from the repo root.

A run can stop before it finishes. Run `lets-go` again to go on. It
reads from Git and GitHub which steps are done. What the new run does
depends on where you run it, and on why the last run stopped:

- **On the change's branch:** it finds the issue from the branch's
  name, prints a dated line for each step already done, and goes on
  from the first unfinished step.
- **In a
  [checkout at the default branch](references/terms.md#checkout-at-the-default-branch),
  with the issue number:** it finds the change's branch, here or on
  `origin`, switches to it, and goes on the same way. It does not claim the issue again.
- **In a checkout at the default branch, with an epic's number:** it
  starts the epic run again. It gives each story whose pull request is
  ready, merged or closed its line, resumes each story this user
  started, and builds the rest.
- **In a checkout at the default branch, with nothing:** it does not
  resume. It picks the next ready issue, and a claimed issue is never
  ready. To resume, give the issue number, or run it on the change's
  branch.
- **After a failed step:** the run that failed never runs that step
  again. A new run starts it afresh, in a new session, with the answers
  given so far. A failed shape step has no branch: the run says to run
  `lets-shape` on the idea or the issue.
- **After the pull request is merged or closed:** there is nothing to
  resume, and the run stops.

In questions and progress reports, keep the fixed report formats below,
and explain their evidence and reasons in plain words.

## The run at a glance

Start at [Read the settings](#read-the-settings). The table below shows
the route through the run; each linked part gives its detailed actions.
A run goes through these parts, in this order.
[Start from an idea](#start-from-an-idea),
[Run the shape step](#run-the-shape-step) and
[Run the epic](references/epic-run.md#run-the-epic) run only when the
request or the
[packet](references/terms.md#packet) needs them.
[Run the epic](references/epic-run.md#run-the-epic) runs only in an epic
run, when the run's
issue is an epic. An epic run builds the stories of one wave at the
same time, each in a git worktree of its own, and starts the next wave
once every story of this one is settled. Each
part runs in this session. A part is not a step, and has no step report.
The shape step that [Run the shape step](#run-the-shape-step) runs is a
step, and has a report.

Some parts run a [procedure](references/terms.md#procedure), a section
under [Procedures](#procedures). A part or another procedure runs it,
and it returns its result to what ran it.
[Find the source of demand](#find-the-source-of-demand) finds the run's
issue: the one the user named, the one an idea's words describe, or
`next`. `next` is the first ready issue on the backlog, as that
procedure ranks it.

| Part | What it does | Runs in | Next | Stops when |
|---|---|---|---|---|
| [Read the settings](#read-the-settings) | Reads the default question mode, the default branch and the current branch, and decides whether the run is in a checkout at the default branch | this session | [Read the request](#read-the-request) | `lets go questions` fails, or `git fetch origin <default>` fails |
| [Read the request](#read-the-request) | Takes a question mode off the request, after asking the user when the mode word sits beside an idea, then finds the issue from the branch and the request | this session | [Check the issue](#check-the-issue), or [Start from an idea](#start-from-an-idea) for an idea; [Take up the story run](references/story-run.md#take-up-the-story-run) in a story run's child | An idea outside a checkout at the default branch, an idea `lets go shape-name` rejects, no issue that matches the branch, or [Find the source of demand](#find-the-source-of-demand) returns `nothing-ready` |
| [Start from an idea](#start-from-an-idea) | Resumes a discovery of the idea, or searches for an issue that is the same work | this session | [Check the issue](#check-the-issue) for the same work; otherwise [Run the shape step](#run-the-shape-step) | Never |
| [Check the issue](#check-the-issue) | Reads the blockers, looks for the change's branch, finds the source of demand, confirms the packet and prints shape's line | this session | [Run the shape step](#run-the-shape-step) when the packet needs shaping, the epic is empty or its discovery stopped, and shape can run; [Run the epic](references/epic-run.md#run-the-epic) for any other epic in a checkout at the default branch, after [Stack the story](references/epic-run.md#stack-the-story) or [Take up a started story](references/epic-run.md#take-up-a-started-story) settles a story, or when a stop ends a story's run; otherwise [Route](#route) | An open blocker with no branch, outside an epic run; [Find the source of demand](#find-the-source-of-demand) returns `unresolved`; [Confirm the packet](#confirm-the-packet) returns `epic` outside a checkout at the default branch, or `needs-shape` when shape cannot run; or the epic is a finished epic, or an epic with no stories after shaping, or its discovery stopped when shape cannot run |
| [Run the shape step](#run-the-shape-step) | Runs `lets-shape` on the idea or the issue | this session; its step runs in a fresh one | [Check the issue](#check-the-issue) | The discovery map has edits of its own, or the step fails or asks a settled question again |
| [Run the epic](references/epic-run.md#run-the-epic) | Starts or goes on with an epic run: picks the epic's next ready story, waits for the children of a wave, or ends the epic run | this session | [Check the issue](#check-the-issue) with the picked story; [End of the run](#end-of-the-run) when no story is left | `lets delegate step wait` fails, so the epic run cannot wait for its children |
| [Route](#route) | Picks the change's schema, and says the route line | this session | [Enter the branch](#enter-the-branch) | Never |
| [Enter the branch](#enter-the-branch) | Claims the issue and creates the branch, or switches to the branch and brings it up to date, then sets the schema. In an epic run, it checks the branch out in the story's own worktree instead | this session | [Set the question mode](#set-the-question-mode); [Read the request](#read-the-request) after a lost claim; [Run the epic](references/epic-run.md#run-the-epic) after a lost claim in an epic run, or when a stop ends a story's run | [Claim](#claim) returns `unresolved`, `checkpoint-failed`, `claim-failed` or `branch-failed`, or `taken` for a named issue or for the third time outside an epic run; the import returns `import-failed`; the epic-run map commit returns `commit-failed` or `restore-failed`; or the branch has diverged |
| [Set the question mode](#set-the-question-mode) | Picks `ask` or `auto`, and says why | this session | [Walk the step table](#walk-the-step-table); [Start the story run](references/epic-run.md#start-the-story-run) in an epic run | Never |
| [Walk the step table](#walk-the-step-table) | Reads the records, then runs each step that is not done | this session; its step runs in a fresh one | [End of the run](#end-of-the-run); [Run the epic](references/epic-run.md#run-the-epic) in an epic run, also when a stop ends a story's run; [End the story run](references/story-run.md#end-the-story-run) in a story run's child, also when the walk stops | The records disagree, the pull request is merged or closed, a step fails, reports done when its record says otherwise, or asks a settled question again, or a dispute round fails |
| [End of the run](#end-of-the-run) | Prints the pull request's URL, or each story's line in an epic run | this session | Nothing: the run is over | Always |

Any part also stops when a `lets backlog` command returns an error, as
[Backlog errors](#backlog-errors) says. In an epic run, a stop while
the run is on a story ends only its story's run, as
[A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
says. A stop between stories, such as an error in a pick, still ends
the epic run.

## Placeholders

A name in angle brackets is a placeholder. Each one stands for one
thing, the same everywhere in this skill. Fill it in from where the run
sets it.

`lets backlog` names each item by its `key` field, and shows it by
its `label` field: `149` and `#149` on GitHub. In anything shown to a person,
`#<i>`, `#<parent>`, `#<story>`, `#<blocker>`, `#<failed>`,
`#<other>`, `#<a>`, `#<b>` and `#<c>` stand for the item's
`label` field: a printed line, a question, or text written in an issue. In a
command, `<i>`, `<parent>` and `<story>` stand for its `key` field. With the
GitHub backlog provider, the label is `#` and the number, so each line
reads as it always has.

| Placeholder | What it stands for | Where the run sets it |
|---|---|---|
| `<i>` | The run's issue, as its key: the key the user named, the issue `next` or [Run the epic](references/epic-run.md#run-the-epic) picked, or the issue or parent a shape step shaped. Or, inside `next`, the candidate it is checking | [Read the request](#read-the-request), the shape step's report, or `next`, for each candidate |
| `<issue-url>` | The URL of `<i>` | [Confirm the packet](#confirm-the-packet), from the `url` field that `lets backlog item <i>` prints |
| `<parent>` | A parent issue, as its key: an epic that discovery filed, a discovery in progress, or the epic of an epic run | The shape report's `epic` line, [Find the input's discovery](references/shape.md#find-the-inputs-discovery), or, for an epic run, [Check the issue](#check-the-issue) before [Run the epic](references/epic-run.md#run-the-epic) |
| `<story>` | One story, as its key: a story that a shape step's report names, or a story of an epic run | Each `story` line of the shape report, or [Run the epic](references/epic-run.md#run-the-epic), for the story it picks or settles |
| `<blocker>` | An open issue that blocks a story, as its key. For a stacked story, the blocker it stacks on | The story's `blockedBy` field, from `lets backlog item <story>` in [Run the epic](references/epic-run.md#run-the-epic), the blocker read in [Stack the story](references/epic-run.md#stack-the-story), or a pull request's base in [Read a pull request's base](references/epic-run.md#read-a-pull-requests-base) |
| `<blocker-branch>` | A met blocker's branch, the `headRefName` of its pull request. For a stacked story, the branch it stacks on | [Stack the story](references/epic-run.md#stack-the-story), from the `gh pr list` read, or [Read a pull request's base](references/epic-run.md#read-a-pull-requests-base), from `<pr-base>` |
| `<blocker-pr>` | The number of a stacked story's blocker's pull request | [Stack the story](references/epic-run.md#stack-the-story) or [Take up a started story](references/epic-run.md#take-up-a-started-story), from the `gh pr list` read |
| `<a>` | The first open blocker of a story whose blockers' branches no one branch contains, as its key. The line that names them all shows it | [Stack the story](references/epic-run.md#stack-the-story) |
| `<b>` | The second such open blocker, as its key, in the same line | [Stack the story](references/epic-run.md#stack-the-story) |
| `<login>` | The login of a person assigned to a story | The story's `assignees` field, from `lets backlog item <story>` or [Claim](#claim), in [Run the epic](references/epic-run.md#run-the-epic) |
| `<failed>` | The story whose run failed or stopped, as its key, in the line of a story that depends on it | [A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run) |
| `<step name>` | A step's name in plain words, as its `Failed` line names it, such as `review build` | [A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run), from the failed step, or, in a story run's child, [Story run](references/story-run.md), from the step the walk is on |
| `<story-name>` | The part of a story's title before ` — `, or the whole title when it has none | [Run the epic](references/epic-run.md#run-the-epic), when it settles the story |
| `<paths>` | The changed discovery maps, one path each | [Commit the discovery map](references/shape.md#commit-the-discovery-map), from its `git status` command |
| `<pr-base>` | The base branch of a story's pull request, its `baseRefName` | [Run the epic](references/epic-run.md#run-the-epic) or [Take up a started story](references/epic-run.md#take-up-a-started-story), from its `gh pr list` read |
| `<story-pr>` | The number of a story's pull request, which [Read a pull request's base](references/epic-run.md#read-a-pull-requests-base) edits by | [Run the epic](references/epic-run.md#run-the-epic) or [Take up a started story](references/epic-run.md#take-up-a-started-story), from its `gh pr list` read |
| `<pr-url>` | The URL of a story's pull request, in an epic run | [Run the epic](references/epic-run.md#run-the-epic), when it settles a built story, or [End the story run](references/story-run.md#end-the-story-run), in a story run's child |
| `<pr>` | The number of the change's pull request | `lets go records <name>`, from the row's record's `pr`, in [Walk the step table](#walk-the-step-table) |
| `<name>` | The change's name: the part of `<i>`'s title before ` — `. On a change's branch, it is `<branch>` | [Check the issue](#check-the-issue), from the blocker read's title. After a shape step, [Check the issue](#check-the-issue) sets it again from the shaped issue's title |
| `<branch>` | The branch the run started on, when the checkout is not at the default branch. In a story run's child, the branch it started on, whatever it is | [Read the settings](#read-the-settings), from `git branch --show-current` |
| `<default>` | The repository's default branch | [Read the settings](#read-the-settings) |
| `<start-branch>` | The branch the run started on, whatever it is: `<default>`, or the branch of a checkout at the default branch on a branch of its own, such as `t3/d0dcada9`. The shape step's prompt names it | [Read the settings](#read-the-settings), from `git branch --show-current` |
| `<start>` | The full commit that HEAD and `origin/<default>` shared when check 3 passed. It is set only in a checkout at the default branch on a branch of its own, and it stays the same for the whole run | [Read the settings](#read-the-settings), from check 3's `git rev-parse` |
| `<path>` | A story's git worktree in an epic run: `.workspace/lets-go/worktrees/<name>` in the epic run's checkout for a worktree the epic run creates, or the path `git worktree list --porcelain` prints for one it reuses | [Claim](#claim) or [The story's worktree](#the-storys-worktree) |
| `<shape-name>` | The shape step's name: the `name` that `lets go shape-name` prints for the step's input | [Read the request](#read-the-request) for an idea, [Check the issue](#check-the-issue) for an issue, [Find the input's discovery](references/shape.md#find-the-inputs-discovery) for the input an epic's `Input:` line names, and [Read the report](#read-the-report) for the inputs whose answers it removes |
| `<claim>` | The unique token of this session's claim | [Claim](#claim), from the command's `claim` field |
| `<idea>` | The idea, in the user's words | [Read the request](#read-the-request), or, for an epic's stopped discovery, the epic's `Input:` line in [Find the input's discovery](references/shape.md#find-the-inputs-discovery) and [Run the shape step](#run-the-shape-step) |
| `<word>` | The one word left of the request, before `lets backlog key` says whether it names an issue | [Read the request](#read-the-request) |
| `<step>` | One step or the contracts round, as `--name`, file names and the *Step* column name it: `shape`, `plan`, `review-plan`, `build-contracts`, `test`, `build` or `review-build`. A review step's own session and the contracts round run with `<for>`, not `<step>` | [The step table](#the-step-table), at the row the walk runs, or `shape` in [Run the shape step](#run-the-shape-step) |
| `<for>` | The `--for` value that starts a step's own session: `<step>` for shape, plan, test and build, `plan` for review plan, and `build` for build contracts and for review build | [The change's name](#the-changes-name) |
| `<session>` | A step's session label: `<name>`, a hyphen and `<step>` for plan, review plan, build contracts, test, build and review build, `<shape-name>-shape` for shape, or `<name>-test-dispute` for a dispute round | [The change's name](#the-changes-name), or [Start the round](#start-the-round) for a dispute round |
| `<mode>` | The question mode, `ask` or `auto` | [Set the question mode](#set-the-question-mode), or [Run the shape step](#run-the-shape-step), before shape. In a story run's child, [Take up the story run](references/story-run.md#take-up-the-story-run), from the story prompt |
| `<schema>` | The change's schema | [Enter the branch](#enter-the-branch). In a story run's child, [Take up the story run](references/story-run.md#take-up-the-story-run), from the story prompt |
| `<route line>` | The line [Route](#route) says, such as `Route: lets-minimal, because #<i> is a Chore.` | [Route](#route). In a story run's child, [Take up the story run](references/story-run.md#take-up-the-story-run), from the story prompt |
| `<title>` | The title of the issue the line names | The command or report line that names the issue |
| `<date>` | The date on a printed line | [The step lines](#the-step-lines), for each kind of line |
| `<sha>` | A commit's short hash, or the commit a review names | `lets go records <name>`, from the row's record's `commit`, in [Walk the step table](#walk-the-step-table), the review plan report, or a dispute round's `test changed: commit <sha>` line |
| `<verdict>` | A plan review's verdict | `lets go records <name>`, from the `review-plan` record's `verdict`, in [Walk the step table](#walk-the-step-table), or the review plan report |
| `<test>` | The name of a test that the build agent disputes | [Run a dispute round](#run-a-dispute-round), from the `test` of the question's `dispute` |
| `<file>` | The file of that test | [Run a dispute round](#run-a-dispute-round), from the `file` of the question's `dispute` |
| `<question>` | The build agent's question about that test, word for word | [Run a dispute round](#run-a-dispute-round), from the question's `question` |
| `<note>` | The test writer's note on a gap in the specs | [Run a dispute round](#run-a-dispute-round), from the round's `gap in the specs: <note>` line |
| `<reason>` | Why a step failed, or why a dispute round failed, or the test writer's reason for keeping a disputed test, or, in a story's line in an epic run, why the story was not built or its walk stopped, or, in a wave's line, why a story waits for `#<other>` | [The step lines](#the-step-lines), from a `failed` report's `reason`, or from [Read the report](#read-the-report) when a `done` report fails its check. For a dispute round, [Run a dispute round](#run-a-dispute-round), from the round's report. In a story's line, [Run the epic](references/epic-run.md#run-the-epic). In a wave's line, the story's `reason` field in the waves file, from [Run the epic](references/epic-run.md#run-the-epic) |
| `<first>` | The first model of the ranked options | The `lets-choose-model` skill's result, in [Run a step](#run-a-step) or [Start the story run](references/epic-run.md#start-the-story-run) |
| `<second>` | The second model of the ranked options | The `lets-choose-model` skill's result, in [Run a step](#run-a-step) or [Start the story run](references/epic-run.md#start-the-story-run) |
| `<kebab-name>` | The part of an issue title before ` — `, in `lets-shape`'s template | The issue's title |
| `<one-line outcome>` | The part of an issue title after ` — `, in `lets-shape`'s template | The issue's title |

## Backlog errors

The run reads and claims the backlog through `lets backlog`, and lists
the discovery parents of
[Find the input's discovery](references/shape.md#find-the-inputs-discovery)
with `lets backlog parents`. Each `lets backlog` command prints one JSON
object. When the object
holds the `error` field, the backlog cannot answer.

The one exception is `error: unsupported` from `lets backlog thread <i>`:
the backlog keeps no comments. Do not stop. Read it as an issue with no
comments, as
[Issue comments](../lets-shape/references/issue-comments.md#fetch-the-thread)
says, and go on.

On any other error, stop: claim nothing more, and run no step. In an epic run, while the run is on a story, this
stop ends only its story's run, as
[A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
says. A stop between stories, such as an error in a pick, still ends
the epic run. When children of the wave run at that stop, first start
no other story, and walk none: wait for each child that runs, and
settle its story, as
[Wait for the wave](references/epic-run.md#wait-for-the-wave) says.
Say what the error is:

- **`error: no-backlog`:** no Project is linked to the repository. Say to run
  the `lets-setup-backlog` skill.
- **`error: several-backlogs`:** list each Project's `title` field and
  `url` field from its `projects` field, and ask the user to unlink the extras. Never pick one
  yourself.
- **Any other error,** such as `error: backend-failed` when the
  backlog provider's tool fails, or `error: unknown-backlog-provider`:
  show its `message` field.
  When it carries the `claim` field, show the token. The user can run
  `lets backlog release <i> --claim <claim>`. Say the issue may still
  hold your assignment or claim comment. Do not retry.

Each part and procedure that runs a `lets backlog` command links here
for its errors.

## Read the settings

Read the user's default question mode. Run this once, before anything
asks GitHub:

```bash
lets go questions
```

It prints one JSON line, such as `{"questions":"auto"}`. Keep its
`questions` for the whole run: `ask`, `auto`, or `null` when the
`lets` config sets none. If it exits non-zero, show the user its
stderr and stop: claim nothing, and run no step. Then find the
default branch with
`gh repo view --json defaultBranchRef --jq .defaultBranchRef.name`,
and run `git branch --show-current`.

Then decide, once, whether the run is in a
[checkout at the default branch](references/terms.md#checkout-at-the-default-branch).
Keep the answer to the end of the run. A shape step's edits to the
discovery map do not change it, and no later part runs these checks
again. The first of these that matches wins:

- **`git branch --show-current` prints `<default>`:** the checkout is
  at the default branch. Run none of the checks below, whatever changes
  the checkout holds.
- **The request starts with `You run a story run of a lets-go epic run:`:**
  this session is a story run's child. Run none of the checks below:
  [Take up the story run](references/story-run.md#take-up-the-story-run)
  checks only that `<branch>` is `<name>`.
- **Any other branch, `<branch>`:** run the three checks below, in
  order. The checkout is at the default branch only when all three
  pass. Stop checking at the first that fails: the checkout is then
  not at the default branch.

  1. Search for the change's issue. On an error, act as
     [Backlog errors](#backlog-errors) says.

     ```bash
     lets backlog find <branch>
     ```

     Keep the entries of its `issues` field whose title starts with
     `<branch> — `: these are the matches, which
     [Read the request](#read-the-request) reads. The check passes when
     there are none. A match means `<branch>` is a change's branch.
  2. Check that the checkout has no changes outside `.workspace/`:
     staged, unstaged or untracked. Ignored files do not count.

     ```bash
     git status --porcelain -- . ':(exclude).workspace'
     ```

     The check passes when it prints nothing.
  3. Check that HEAD is the commit of `origin/<default>`:

     ```bash
     git fetch origin <default>
     git rev-parse HEAD origin/<default>
     ```

     The check passes when `git rev-parse` prints the same commit on
     both lines. Keep that full commit as `<start>` for the whole run:
     [Claim](#claim) creates each new branch from it, so a later fetch
     that moves `origin/<default>` cannot move where a branch starts.
     When the fetch fails, show Git's error and stop: claim nothing,
     and run no step. Without the fetch, the run cannot tell where it
     is.

Next: [Read the request](#read-the-request).

## Read the request

When the request starts with
`You run a story run of a lets-go epic run:`, this session is a story
run's child: go to
[Take up the story run](references/story-run.md#take-up-the-story-run),
and read nothing else here. An epic run wrote that request, and has
claimed the story already. Otherwise, go on below.

Read the request. A leading or trailing `ask` or `auto` may name the
question mode. When the rest of the request is a number or nothing, the
word names the question mode: take it off, and keep it for
[Set the question mode](#set-the-question-mode). When the rest is
words, in a checkout at the default branch, ask the user whether the
word names the question mode or is part of the idea. Show both readings: for
`ask before deleting the branch`, the question mode `ask` with the idea
`before deleting the branch`, or the idea
`ask before deleting the branch`. Ask it in either mode, before
[Start from an idea](#start-from-an-idea) runs: it asks what the
request says, not which question mode to use. When the user says the
word names the question mode, take it off, and keep it for
[Set the question mode](#set-the-question-mode). Otherwise the word
stays in the idea, and [Set the question mode](#set-the-question-mode)
takes the question mode from its next source. On another branch, ask
nothing about the word: words stop the run there.

What is left is one of these:
- **A number:** one word that is one of the backlog provider's item
  keys, such as `#149` or `149` on GitHub, or `PROJ-12` on Jira. It
  names the issue.
- **Words:** anything else. They are an idea, kept word for word.
- **Nothing.**

When what is left is one word, ask `lets backlog key` whether it is one
of the backlog provider's item keys. Pass the word as one argument in
single quotes, after `--`, and write each `'` in it as `'\''`:

```bash
lets backlog key -- '<word>'
# example
lets backlog key -- 'can'\''t'
```

When it prints a key in its `key` field, the word names an issue, and
that key is `<i>`. On `key: null`, the word is words, such as `refactor`.
Ask it before the discovery query and the title search. On an error,
act as [Backlog errors](#backlog-errors) says.

Then find the issue, `<i>`, from the checkout the run started in, as
[Read the settings](#read-the-settings) decided, and what is left of the
request:

| The checkout | A number | An idea | Nothing |
|---|---|---|---|
| A checkout at the default branch | The number is `<i>`. Go to [Check the issue](#check-the-issue) | Run `lets go shape-name --idea`. When it fails, stop. Otherwise go to [Start from an idea](#start-from-an-idea) | Run `next`. Its pick is `<i>`: print the `Picked` line, and go to [Check the issue](#check-the-issue). When nothing is ready, stop |
| Another branch, `<branch>` | When the number is one of the matches, it is `<i>`: go to [Check the issue](#check-the-issue). Otherwise stop | Stop: an idea needs the default branch | When exactly one issue matches, it is `<i>`: go to [Check the issue](#check-the-issue). When none or several do, stop |

With an idea in a checkout at the default branch, name its shape step
first. Pass the idea as one argument in single quotes, and write each
`'` in it as `'\''`, as for `lets backlog key`:

```bash
lets go shape-name --idea '<idea>'
# example
lets go shape-name --idea 'fix lets-sync — quiet output'
```

When it exits non-zero, show the user its stderr, and stop, claiming
nothing and running no step. For an idea with no letter or digit in
any script, such as `???`, it says that an idea needs at least one
letter or digit. This comes before the discovery query and the title
search, which such an idea gives nothing to work with. Otherwise it
prints one JSON line: keep its `name` as the idea's `<shape-name>`,
and its `answers` as the idea's answers file. A letter in any script
counts: `ログを直す` is an idea, and its `<shape-name>` is
`idea-ログを直す-bffc2164`.

With nothing in a checkout at the default branch, run the `next` case
of [Find the source of demand](#find-the-source-of-demand), over the
whole backlog. On its result:
- **`picked`:** print:

  ```text
  Picked #<i>: <title>, the next ready issue.
  ```

  That issue is `<i>`.
- **`nothing-ready`:** say the backlog has nothing ready, suggest the
  `lets-shape` skill to shape more, and stop, claiming nothing.

On another branch, `<branch>`, when the request is words, say that an
idea needs the default branch, and stop. Otherwise read the matches
that [Read the settings](#read-the-settings) kept: the open issues whose
title starts with `<branch> — `. Do not search again. When the user
gave a number, `<i>` must be the `key` field of one of them. If it is not, say that the issue and the branch do not match,
and stop. When they gave none, exactly one match is the issue. If none
matches, say that `lets-go` runs in a checkout at the default branch or
on a change's branch, and needs the issue number on a change's
branch. Stop. If several match, say that `lets-go` needs the issue number, and stop.

Next: [Check the issue](#check-the-issue) when the entry table found
`<i>`; [Start from an idea](#start-from-an-idea) for an idea in a
checkout at the default branch;
[Take up the story run](references/story-run.md#take-up-the-story-run)
in a story run's child.

## Start from an idea

Follow its steps in
[the shape file](references/shape.md#start-from-an-idea).

Next: [Check the issue](#check-the-issue) when the user says an issue is
the same work; otherwise [Run the shape step](#run-the-shape-step).

## Check the issue

In an epic run, each stop in this part ends only its story's run, as
[A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
says.

1. Read the blockers of `<i>`. On an error, act as
   [Backlog errors](#backlog-errors) says.

   ```bash
   lets backlog item <i>
   ```

   Its `blockedBy` field lists each blocker with its `state`, and its
   `title` field gives the title. Keep the whole result: the packet check below reads it.
   `<name>` is the change's name, which [Claim](#claim) takes from the
   title. On a change's branch, it is `<branch>`.
2. When the result's `kind` field is `Epic`, an epic has no change's branch,
   so look for none: go on to the blocker decision, as for an issue
   with no branch. Otherwise look for the change's branch, here and on
   `origin`, every time:

   ```bash
   git branch --list <name>
   git ls-remote --heads origin refs/heads/<name>
   ```

   On a change's branch, the branch exists: you are on it. Run the
   `git ls-remote` there too, to learn whether `origin` has it. Keep
   what you found: [Enter the branch](#enter-the-branch) reads it, and
   does not look again.
3. Decide on an open blocker before anything else in this part runs.

   In an epic run, for the story the epic run picked, when its change's
   branch exists, here or on `origin`, first run
   [Take up a started story](references/epic-run.md#take-up-a-started-story),
   whether or not the story has an open blocker: a resumed story whose
   blockers have all closed still needs its pull request's base read.
   On its result:
   - **`stacked`:** go on, below, with the `<blocker>` it carries.
   - **`not-stacked`:** go on, below.
   - **`settled`:** go back to
     [Run the epic](references/epic-run.md#run-the-epic), which
     picks again. Do not go on with the story.
   - **`fetch-failed`:** say which branch could not be fetched, with
     Git's error, and stop, as
     [A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
     says.
   - **`edit-failed`:** say which pull request's base could not be
     moved, with gh's error, and stop, as
     [A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
     says.
   - **`read-failed`:** say that the story's pull request could not be
     read, with gh's error, and stop, as
     [A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
     says.

   That decides the story's blockers: skip the rest of this decision.

   Otherwise, a blocker whose `state` is `OPEN` is open. When one is:
   - **The branch exists**, here or on `origin`: the user has stacked it
     by hand. Name the open blockers by number, and go on.
   - **It does not exist:** say which open issues block `#<i>`, and
     stop. The user stacks it on the blocker's branch by hand.
     In an epic run, for the story the epic run picked, run
     [Stack the story](references/epic-run.md#stack-the-story) instead
     of stopping. On its result:
     - **`stacked`:** go on, below, with the `<blocker>` it carries.
     - **`settled`:** go back to
       [Run the epic](references/epic-run.md#run-the-epic), which
       picks again. Do not go on with the story.
     - **`fetch-failed`:** say which branch could not be fetched, with
       Git's error, and stop, as
       [A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
       says.

     Outside an epic run, nothing stacks.

   Either way, name a blocker in another repository by its `url`, not
   its number: a bare number means an issue of this repository.
4. Skip [Find the source of demand](#find-the-source-of-demand) for an
   epic, so
   [Check the prerequisite](references/glossary-handoff.md#check-the-prerequisite)
   does not run on the epic: each story's own check runs when the epic
   run ranks it. Go on to [Confirm the packet](#confirm-the-packet),
   below. For any other issue, run
   [Find the source of demand](#find-the-source-of-demand) for `<i>`.
   Its first case runs
   [Check the prerequisite](references/glossary-handoff.md#check-the-prerequisite)
   for the issue. On its result:
   - **`found`:** go on to [Confirm the packet](#confirm-the-packet),
     below.
   - **`unresolved`:** report the unresolved owner or checkpoint it
     carries, and stop, even on a stacked branch.
5. Run [Confirm the packet](#confirm-the-packet). When a result below
   runs
   [Find the input's discovery](references/shape.md#find-the-inputs-discovery)
   or the shape step for `#<i>`, first name the issue's shape step:

   ```bash
   lets go shape-name --issue <i>
   ```

   Keep the `name` it prints as `<shape-name>`, in place of an idea's,
   and its `answers` as the issue's answers file. When it exits
   non-zero, show the user its stderr, and stop. On the result:
   - **`complete`:** check one case first. When the body has an
     `Input:` line that names `#<i>` itself, the issue is an epic that
     discovery shaped in place into this one story. That discovery may
     have stopped before it finished: run
     [Find the input's discovery](references/shape.md#find-the-inputs-discovery)
     for `#<i>`. When it finds `#<i>`, act on the result as on
     `needs-shape`, below, with the reason that its discovery of `#<i>`
     is in progress. Otherwise, go on to the shape line, below.
   - **`needs-shape`:** [run the shape step](#run-the-shape-step) for
     `#<i>` when all of these hold:
     - the user named `<i>`, or said in
       [Start from an idea](#start-from-an-idea) that it is the same
       work;
     - the branch lookup above found no branch, here or on `origin`;
     - no shape step has run in this run.

     Otherwise, when the branch exists, first say that the change has
     started on `<name>`. Say why the packet needs shaping, as the
     result carries it, and show nothing of what a comment says. Say to
     run the `lets-shape` skill on `#<i>`, and stop.
   - **`epic`:** outside a checkout at the default branch, say that an
     epic run needs the default branch, and stop. In a checkout at the
     default branch, sort the epic by the sub-issues the result carries. The first of these that matches
     wins:
     1. **An empty epic:** the `subIssues` field and the
        `closedSubIssues` field are both empty. The epic has no stories yet. When no shape step has run
        in this run, [run the shape step](#run-the-shape-step) for
        `#<i>`, claiming nothing and creating no branch before it. Its
        `lets-shape` shapes the epic in place. When one has, say that
        `#<i>` has no stories after shaping, say to run the `lets-shape`
        skill on `#<i>`, and stop. Before you stop,
        name the maps' edits, as
        [Name the maps' edits](references/shape.md#name-the-maps-edits)
        says for a run that stops after discovery and before
        [Claim](#claim).
     2. **A finished epic:** the `subIssues` field is empty, and the
        `closedSubIssues` field is not. Every story under the epic is closed.
        With `<i>` as `<parent>`, print:

        ```text
        #<parent> is finished: every story under it is closed.
        ```

        Then stop. Claim nothing, create no branch, run no step, and
        leave the epic open.
     3. **An epic with a stopped discovery:** run
        [Find the input's discovery](references/shape.md#find-the-inputs-discovery)
        for `#<i>`. An earlier round may have stopped after Phase 5
        filed some stories, so the epic is only half shaped. When it
        finds one or more, say that a discovery of `#<i>` is in progress
        at each `#<parent>` it found. When no shape step has run in this
        run, [run the shape step](#run-the-shape-step) for the *shape
        input* that the lookup returned with the discovery: its round
        resumes the discovery, or finishes its Finalize.
        The shape input is `#<i>`, or the idea or the issue that the
        epic's `Input:` line names, when the lookup found that input's
        answers. When the lookup returns several discoveries with
        different shape inputs, run the shape step for `#<i>`:
        `lets-shape` asks which one.
        When a shape step has run in this run, say to run the
        `lets-shape` skill on `#<i>`, and stop. Before you stop, name
        the maps' edits, as
        [Name the maps' edits](references/shape.md#name-the-maps-edits)
        says for a run that stops after discovery and before
        [Claim](#claim).
        When it finds none, go on to the next item.
     4. **Any other epic:** When a shape step reported `done` in this
        run, and the run has not printed the `Done shape` line, print it
        first, as [The step lines](#the-step-lines) says. Then go to
        [Run the epic](references/epic-run.md#run-the-epic) with `<i>`
        as `<parent>`, and the
        open sub-issues the result carries.
6. When [Confirm the packet](#confirm-the-packet) returns `complete`,
   shape is done. Print shape's line, as
   [The step lines](#the-step-lines) says.

Next: [Run the shape step](#run-the-shape-step) when
[Confirm the packet](#confirm-the-packet) returned `needs-shape`, or
`epic` for an empty epic or one whose discovery stopped, and shape can
run; [Run the epic](references/epic-run.md#run-the-epic) when it
returned `epic` for any other
epic in a checkout at the default branch, or when
[Stack the story](references/epic-run.md#stack-the-story) settled the
story, or
[Take up a started story](references/epic-run.md#take-up-a-started-story)
did; otherwise [Route](#route).

## Run the shape step

Follow its steps in
[the shape file](references/shape.md#run-the-shape-step).

Next: [Check the issue](#check-the-issue), with the issue or the parent
the step shaped.

## Route

Pick the schema for the change. Top down, first match wins:

| The issue | Schema |
|---|---|
| Kind Chore | `lets-minimal` |
| Size XS or S, and the packet's **Relevant code** says `new` | the flow's schema |
| Size XS or S, and the parent epic's **Shared decisions** names one this story relies on or creates | the flow's schema |
| Size XS or S | `lets-minimal` |
| anything else, including Size unset | the flow's schema |

The flow's schema is the `schema:` line of `openspec/config.yaml`. Say
which schema and why in one line, such as
`Route: lets-minimal, because #<i> is a Chore.` That line goes in the
proposal commit message.

Keep the route line: the plan step needs it.

Next: [Enter the branch](#enter-the-branch).

## Enter the branch

In an epic run, each stop in this part ends only its story's run, as
[A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
says.

1. In a checkout at the default branch, use what
   [Check the issue](#check-the-issue) found when it looked for the
   change's branch, here and on `origin`:
   - **Neither has it:** run [Claim](#claim), which creates the
     branch, and act on its result as below.
   - **Either has it:** the change has started. Do not run
     [Claim](#claim). When `origin` has it, run
     `git fetch origin <name>` first: `git switch` finds a branch on
     `origin` only once it is fetched. Then run `git switch <name>`.
     In an epic run, run no `git switch`: check the branch out in the
     story's own worktree, as
     [The story's worktree](#the-storys-worktree) says.

   Stay on `<name>` for the whole run. In an epic run, the story's
   branch is checked out in its worktree, `<path>`, and the epic run's
   own checkout stays where it is.
2. When you ran [Claim](#claim), act on its result:
   - **`claimed`:** In an epic run, first prepare the worktree
     [Claim](#claim) created, as
     [The story's worktree](#the-storys-worktree) says, whatever the
     result carries. Then, when it carries `verified`, run
     [Import the glossary checkpoint](references/glossary-handoff.md#import-the-glossary-checkpoint)
     with the commits it carries, and act on its result as below. In an
     epic run, run the
     import in `<path>`, each Git command with `git -C <path>`. When it
     fails, remove the worktree with `git worktree remove <path>` before
     its recovery deletes the branch. When
     it carries `no-owned-edits`, run no import. Then, when a shape step
     ran in this run,
     [commit the discovery map](references/shape.md#commit-the-discovery-map).
     In an epic run, use its
     [epic-run form](references/shape.md#commit-the-map-in-an-epic-run),
     in the epic run's own checkout and `<path>`, for the first story
     this epic run claims, and for no later one. On its result:
     - **`committed`:** go on.
     - **`commit-failed`:** say Git's error, and stop, as
       [A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
       says: the story's reason is Git's error.
     - **`restore-failed`:** say Git's error, and that the story's
       branch holds the maps' edits, so the copies left in the epic
       run's checkout can be discarded. Then stop, as
       [A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
       says: the story's reason is Git's error.

     A run with no shape step has no map to commit, and reads no part of
     `references/shape.md`.
   - **`taken`:** In an epic run, settle the story with
     `not built, taken by <login>`, naming each assignee the result
     carries, as
     [Settle a story](references/epic-run.md#settle-a-story) says.
     Count no lost claim, and go back to
     [Run the epic](references/epic-run.md#run-the-epic),
     which picks again. Otherwise, when the user named `<i>` or
     confirmed it, say who has it, and stop. Otherwise `next` picked it:
     count the lost claim. After the third lost claim in this run,
     say that other sessions keep taking the picked issues, and to run
     `lets-go` again. Stop, claiming nothing. This stop applies outside
     an epic run only: an epic run's stories are a fixed set, so it
     always ends. Before that, go back to
     [Read the request](#read-the-request), which runs `next` again.
     Keep the lines printed for the lost issue.
   - **`unresolved`:** report the owner or the definitions it carries,
     and stop, claiming nothing, even for an issue that `next` picked.
   - **`checkpoint-failed`:** report what the check found, and stop.
   - **`claim-failed`:** show its message. Report what may remain by
     its `write` field:

     - `write: assign`: your assignment; no claim token exists.
     - `write: claim`: your assignment and possibly a claim comment.
     - `write: delete-claim`: claim comments and your assignment. After
       release, check that no claim comment or assignment of yours
       remains.
     - `write: unassign`: your assignment and possibly In Progress Status;
       the user fixes both by hand.
     - `write: status`: Status, and possibly your assignment and comment.
       With no comment left, the user resets Status by hand.

     Ask the user to inspect the issue. With a claim comment, they can
     run `lets backlog release <i> --claim <claim>`. Do not release it
     yourself. Stop, and run no step.
   - **`branch-failed`:** show the branch's error it carries. When it
     carries a release error too, show it, and say the issue may still
     hold your assignment or its In Progress Status. Then stop.
3. When you ran
   [Import the glossary checkpoint](references/glossary-handoff.md#import-the-glossary-checkpoint),
   act on its result:
   - **`imported`:** when a shape step ran in this run,
     [commit the discovery map](references/shape.md#commit-the-discovery-map),
     as for `no-owned-edits`.
   - **`import-failed`:** report each cleanup failure it carries, and
     what was kept, with how to recover, and stop.
4. When `origin` has the branch, bring it up to date before you read any
   record. On a change's branch too, [Check the issue](#check-the-issue)
   found whether it does.

   ```bash
   git fetch origin <name>
   git merge --ff-only origin/<name>
   ```

   In an epic run, run the merge in the story's worktree:

   ```bash
   git -C <path> merge --ff-only origin/<name>
   ```

   Skip the fetch when you have just run it above. If the merge cannot
   fast-forward, the branch and `origin` have diverged: the
   [records disagree](references/records.md#records-that-disagree). If
   any command here fails for another reason, show the user its error,
   and stop.
5. Set `<schema>` from the `schema:` line of the first of these files
   that exists:
   - the change's `openspec/changes/<name>/.openspec.yaml`;
   - the archived change's
     `openspec/changes/archive/<YYYY-MM-DD>-<name>/.openspec.yaml`, in
     the folder whose whole name is `<YYYY-MM-DD>-<name>`.
     `<YYYY-MM-DD>` is the date in the archive folder's name.

   When neither exists, it is the schema [Route](#route) picked. Archive
   keeps the file, so an archived change keeps the schema it was built
   with, even when [Route](#route) would now pick another. In an epic
   run, read these files under `<path>`.

Next: [Set the question mode](#set-the-question-mode);
[Read the request](#read-the-request) after a lost claim; in an epic
run, [Run the epic](references/epic-run.md#run-the-epic) after a lost
claim.

### The story's worktree

In an epic run, every story's branch is checked out in a git worktree
of its own, `<path>`, even in a wave of one story, so the stories of a
wave can run at the same time. The epic run's own checkout stays where
it is for the whole epic run. [Claim](#claim) creates the
worktree of a story with no branch. For a story whose branch exists,
here or on `origin`, find or create it:

1. Look for a worktree that has the branch checked out already. An
   earlier epic run may have kept one, or the user may have made one:

   ```bash
   git worktree list --porcelain
   ```

   Each worktree is a group of lines, which starts with its
   `worktree <path>` line. Find the group whose `branch` line is
   `refs/heads/<name>`. When there is one, its path is `<path>`.
   Check it for changes that are not committed, outside `.workspace/`:
   staged, unstaged or untracked. Ignored files do not count.

   ```bash
   git -C <path> status --porcelain --untracked-files=all -- . ':(exclude).workspace'
   ```

   - **It prints nothing:** use that worktree for the story, and create
     none. Go on to prepare it, below.
   - **It prints a line:** say so, and stop, as
     [A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
     says: the story's reason is
     `its worktree at <path> has changes that are not committed`.
     Leave the worktree as it is, with its changes.

   When there is none, go on to the next action.
2. When `origin` has the branch, fetch it, so that `git worktree add`
   can create the local branch from `origin/<name>`. Then add the
   worktree. `<path>` is `.workspace/lets-go/worktrees/<name>`:

   ```bash
   git fetch origin <name>
   git worktree add .workspace/lets-go/worktrees/<name> <name>
   ```

   When a command fails, say Git's error, and stop, as
   [A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
   says: the story's reason is Git's error.

Then prepare the worktree, new or reused. A new worktree holds only
what Git tracks. Find out once per epic run, in the epic run's own
checkout, whether git ignores the project's lets-spec skills:

```bash
git check-ignore -q .agents/skills/lets-go
```

When it exits 0, git ignores them, so the worktree has no `lets-go`
skill and no lets schemas. Write them with `lets sync`, run in the
worktree with the epic run's environment:

```bash
(cd <path> && lets sync)
```

When `lets sync` exits non-zero, say its error, and stop, as
[A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
says: the story's reason is
`lets sync failed in its worktree: ` followed by its error. On any
other exit of `git check-ignore`, run no `lets sync`.
Prepare nothing else in the worktree: the steps install what they need,
as in any fresh checkout.

From here on, every command of the story that reads or writes its
branch runs in `<path>`: the fast-forward, the import, the schema read,
the child session, and the walk in this session when no child session
can start. Run each Git command with `git -C <path>`, and read each
file under `<path>`.

## Set the question mode

Set `<mode>`, the question mode. Take the first of these that is set:
1. The question mode the user named in the request that started the
   run.
2. The question mode `lets go questions` printed in
   [Read the settings](#read-the-settings), when it is not `null`.
3. The Kind's: `auto` for a Chore or a Bug, and `ask` for any
   other Kind, a Story included.
   [Confirm the packet](#confirm-the-packet) reads any other Kind as a
   Story. Before a shape step, the Kind does not count, even when the
   Project has one, as for a Bug whose packet lacks a line. So before a
   shape step, the third source is `ask`.

Never ask the user which question mode to use. The question mode holds
for this run only. Do not run `lets go questions` again. Print the line
for the source you used. `<Kind>` is the issue's Kind on the Project,
which [Confirm the packet](#confirm-the-packet) carries. The last line
is for the third source, before a shape step:

```text
Questions: <mode>, because you asked for it.
Questions: <mode>, because your lets config sets go.questions.
Questions: <mode>, because #<i> is a <Kind>.
Questions: ask, because shape has not run yet.
```

At `auto`, this session answers each question that has a
recommendation, and asks the user the rest. At `ask`, it asks the
user every question.

Next: [Walk the step table](#walk-the-step-table); in an epic run,
[Start the story run](references/epic-run.md#start-the-story-run)
instead.

## Walk the step table

In an epic run, each stop in this part ends only its story's run, as
[A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
says.

After [Set the question mode](#set-the-question-mode), on the branch
`<name>`, run this once from the repo root, before the first row:

```bash
lets go records <name>
```

It reads the tree, the pull request, the archive folder, the change
state and the schema, and prints one JSON object. Each step's record is
under the step's key, as [The step table](#the-step-table) says. `done`
maps each step's key to `true` or `false`. `disagreements` lists the
records that disagree, and `pull-request` holds the pull request's
state. The command's `--help` says how it decides each one.

Act on the output in this order. These are the walk's three stops:

1. **The command exits non-zero.** Show the user its stderr, and stop.
   Run no step. A change state that the walk does not know stops here
   too: stderr names it and holds the CLI's instruction.
2. **`pull-request` is `MERGED` or `CLOSED`.** For `MERGED`, say that
   the change is merged and the run is finished. For `CLOSED`, say that
   the change was rejected and there is nothing to resume. Stop, and
   run no step. These stops run only when the branch still exists and
   the run finds its issue. That happens for a stacked pull request
   merged into the branch below it, for a pull request closed without
   merging, and for a closed issue the user names on the default
   branch. In the first two cases the issue stays open.
3. **`disagreements` is not empty.** The
   [records disagree](references/records.md#records-that-disagree).
   Stop as that section says.

Then walk [The step table](#the-step-table) from the top row: plan,
review plan, build contracts, test, build and review build.
[Check the issue](#check-the-issue) has printed shape's line already. At
each row, read the row's answer from `done`, in the latest output of
`lets go records <name>`: the one from before the walk, or the one from
after the last `done` report. Run no other read to decide it. For review
plan, the command applies *Check an earlier review* in the
`lets-review-plan` skill, so do not apply that rule here.

Then settle the row:

- **Done (`true`):** the step was done before this run. Print its Skip
  line from the table, and run nothing. Review plan on `lets-minimal`
  has a fixed line: print it, and fill nothing. So do build contracts
  and test with a `null` record: print the fixed line that the same
  output's `build` answer picks, and fill nothing. For any other row, fill
  the line from the record under the row's *Step* key, in the same
  output: `<date>` from its `date`, `<sha>` from its `commit`, `<pr>`
  from its `pr` and `<verdict>` from its `verdict`. Do not run
  `git log`, or cut a section out of the pull request's body, to fill
  the line. Then go on to the next row.
- **Not done (`false`):** run the step, as [Run a step](#run-a-step)
  says. Then [read its report](#read-the-report). After a `done` report,
  it runs `lets go records <name>` again, checks the report, and says
  what to print and whether the walk goes on. The rows after it read
  that newer output, because the step changed the records.

Next: [End of the run](#end-of-the-run), when no row is left; in an
epic run, [Run the epic](references/epic-run.md#run-the-epic) instead,
which settles the
story and picks the next one; in a story run's child,
[End the story run](references/story-run.md#end-the-story-run), also
when the walk stops.

## End of the run

The walk prints each row's line when it settles the row, as
[The step lines](#the-step-lines) says. A failed step ends the walk.

When review build reports `done`, and
[Read the report](#read-the-report) has checked it against the records,
its [Finish the change](../lets-review-build/SKILL.md#finish-the-change)
has marked the pull request ready for review. When the walk is over,
print the pull request's URL. A failed shape has none: there is no
branch yet. Nor does a step that failed before the branch had a pull
request: say that the branch has no pull request yet.

```bash
gh pr view <name> --json url --jq .url
```

In an epic run, print every line of
`.workspace/lets-go/epic-<parent>-lines.txt`, in order, instead of a
pull request's URL:
[Run the epic](references/epic-run.md#run-the-epic) has settled every
story, and each built story's line holds its pull request's URL.

`lets-go` keeps no state of its own. Its files in `.workspace/lets-go/`
are scratch: without them, a new run reaches the same step.

The run is over.

## Procedures

A part or another procedure runs each procedure below, as
[Claim](#claim) runs
[Glossary preflight](references/glossary-handoff.md#glossary-preflight).
Each one returns its result to what ran it.

### Find the source of demand

Parallel sessions share the backlog, so claim the issue before you
create its change branch, OpenSpec artifacts or code. When shaping runs,
it comes first and may create the issue, its parent and stories, and a
glossary holding branch.

Each `lets backlog` command it runs acts on an error as
[Backlog errors](#backlog-errors) says.

A **Glossary handoff** is the section `lets-shape` writes in a story's
issue body when shaping added glossary terms. It records which issue
owns the definitions, and where the owner's glossary commits are. Read
[the glossary handoff](references/glossary-handoff.md) only for an
issue whose body has a **Glossary handoff** section. For an issue with
none,
[Check the prerequisite](references/glossary-handoff.md#check-the-prerequisite)
returns `resolved`, and you read no file.

Take the first case that applies:

1. **The run has an issue, `<i>`.** Use it.
   [Check the issue](#check-the-issue) has read its blockers already,
   and decided on an open one. Run
   [Check the prerequisite](references/glossary-handoff.md#check-the-prerequisite)
   for it. The result is `found` when that returns `resolved`, and
   `unresolved` when it returns `unresolved`.
2. **The run has described work, but no issue.** Search open issue
   titles for it. Pass only the idea, as one argument in single quotes,
   so the shell passes `$`, quotes and backticks unchanged. Write an
   apostrophe as `'\''`. The command limits the search to titles.

   ```bash
   lets backlog find '<idea>'
   # example
   lets backlog find 'fix user'\''s $HOME display'
   ```

   The result is `matches` when it found issues, or `no-match` when it
   found none.
3. **Otherwise, take `next`.** List the ready issues, best first:

   ```bash
   lets backlog ready
   ```

   A ready issue is one of this repository's issues on the Project. Its
   Status is Todo, its Kind is not Epic, and its priority is Must,
   Should or Could. Nobody is assigned to it, and no open issue blocks
   it. A Wont is never a candidate. The issues in its `issues` field are
   the candidates, ranked Must, then Should, then Could, then the oldest
   issue first. An epic run narrows the candidates to the current
   wave with `--only`, as *Pick the next story* in
   [Run the epic](references/epic-run.md#run-the-epic) says. After a
   lost claim outside an
   epic run, leave out every issue lost in this run: each one for which
   [Claim](#claim) returned `taken`. Pass their keys with `--exclude`,
   such as `lets backlog ready --exclude 149`.

   Check each candidate in rank order, with its key as `<i>` while
   you check it. Run
   [Check the prerequisite](references/glossary-handoff.md#check-the-prerequisite),
   then [Confirm the packet](#confirm-the-packet). Take the first
   candidate for which they return `resolved` and `complete`: the result
   is `picked`. Skip any other, and keep why: its prerequisite is
   unresolved, or its packet is not complete. Fetching, the commit
   checks and the rehearsal wait for [Claim](#claim), and run only for
   the candidate you pick. When no candidate is left, the result is
   `nothing-ready`, and you pick no candidate.

It returns one of these results:

- `found`: the run has an issue, and its prerequisite is resolved. It
  carries `<i>`.
- `unresolved`:
  [Check the prerequisite](references/glossary-handoff.md#check-the-prerequisite)
  returned it for the run's issue, as its list says.
- `matches`: the search for described work found issues. It carries
  each one's key, label and title, from the search's `issues` field.
- `no-match`: the search found no issue.
- `picked`: `next` took a candidate. It carries the candidate's key,
  label and title.
- `nothing-ready`: `next` has no candidate left. It carries each
  candidate it left out, and why: its blocker, its assignee, an
  unresolved prerequisite, or a packet that is not complete.

Return to the part that ran it, with the result.

### Confirm the packet

Read the issue, with its fields on the Project. When
[Check the issue](#check-the-issue) has read `<i>` in this run, use
that result, and run nothing. On an error, act as
[Backlog errors](#backlog-errors) says.

```bash
lets backlog item <i>
```

- If its `kind` field is `null`, the issue is not on the Project, or has no
  Kind: it is not shaped. The result is `needs-shape`: return it now.
- If its `kind` field is `Epic`, the result is `epic`: return it now.

Read the whole body. Check that every required line for its Kind is
there and filled in. These are the lines of the `lets-shape` skill's
issue templates:

| Kind | Required lines |
|---|---|
| Chore | the one-line outcome |
| Bug | the one-line outcome, **Expected**, **Actual**, **How to reproduce**, **Relevant code**, **Scope** |
| Story, and any Kind this table does not name | the one-line outcome, **Persona served**, **Journey segment**, **MoSCoW**, **Why this story / why now**, **Depends on**, **Scope**, **Relevant code** |

If a line is missing, or still holds a placeholder in angle brackets,
the result is `needs-shape`: return it now. Never write or fix the
packet yourself.

Then read the issue's thread as
[Issue comments](../lets-shape/references/issue-comments.md) says, and
keep the result: [The step lines](#the-step-lines) take shape's date
from it. When the thread read returns `error: unsupported`, the backlog
keeps no comments, so no comment is unread: skip the rest of this
paragraph. A
read marker is a comment that `lets-shape` posts when it has read the
thread, as
[The read marker](../lets-shape/references/issue-comments.md#the-read-marker)
says. Read a comment's first line only, to find read markers. The
watermark is the later of the body's last edit and the newest read
marker. When neither exists, every comment is after it. A comment is
unread when it was created or edited after both the body's last edit and
the newest read marker: after the watermark. An unread comment makes the
result `needs-shape`, whoever wrote it. A read marker or a valid claim
comment never does. Recognize claim comments as
[Claim comments](../lets-shape/references/issue-comments.md#claim-comments)
says; they never advance the watermark.

For a Story with a parent, read the **Shared decisions** section of the
`body` in its `parent` field, when it has one. Run no other command for it.
[Route](#route) needs it.

It returns one of these results:

- `complete`: the issue has a Kind other than Epic, every required line
  is there and filled in, and no comment is past the watermark. It
  carries the Kind, the Size, and the parent's **Shared decisions**.
- `needs-shape`: the issue is not on the Project or has no Kind, a line
  is missing or holds a placeholder, or comments are unread. It carries
  which. For a line, it carries the line. For unread comments, it
  carries how many there are, each one's author as
  [Issue comments](../lets-shape/references/issue-comments.md) shows
  it, and the date that put it past the watermark: its edit date, else
  its creation date. It carries nothing of what a comment says.
- `epic`: the Kind is Epic. It carries the open sub-issues in the
  item's `subIssues` field and the closed ones in its
  `closedSubIssues` field.

When [Find the source of demand](#find-the-source-of-demand) ran it, for
a candidate of `next`, return to
[Find the source of demand](#find-the-source-of-demand). Otherwise,
return to the part that ran it, with the result.

### Claim

1. Name the change after the issue title. Every Kind's title is
   `<kebab-name> — <one-line outcome>`, so the name is the part before
   the dash.
2. When the issue's body has no **Glossary handoff** section,
   [Glossary preflight](references/glossary-handoff.md#glossary-preflight)
   returns `no-owned-edits`, and you read no file. Otherwise run
   [Glossary preflight](references/glossary-handoff.md#glossary-preflight)
   against the proposed base, what the change's branch is created from
   below: the default branch, or `<start>` in a checkout at the default
   branch on a branch of its own. For a stacked story, the proposed
   base is `origin/<blocker-branch>`. When it returns
   `unresolved` or `checkpoint-failed`, return that result now, before
   you assign the issue.
3. Claim the issue. On an error, act as
   [Backlog errors](#backlog-errors) says.

   ```bash
   lets backlog claim <i>
   ```

   It returns `result: taken` before any write if someone has the
   issue. When two sessions claim at once, it normally picks one winner
   and gives the other `result: taken`. The
   [claim comment](../lets-shape/references/issue-comments.md#claim-comments)
   reference describes its format and read-lag risk.

   On its `result` field:
   - **`result: claimed`:** keep its `claim` field as `<claim>` for
     release, then go on, below.
   - **`result: taken`:** another session has the issue. The result is
     `taken`. Return it now.
   - **`result: failed`:** a write failed. The result is
     `claim-failed`. Return it now, before you create a branch, and
     undo nothing.
4. Create a branch with the change's name off the default branch.
   Outside an epic run, on the default branch itself, create it off
   `<default>` and switch this checkout to it:

   ```bash
   git switch -c <name> <default>
   ```

   Outside an epic run, in a checkout at the default branch on a branch
   of its own, such as `t3/d0dcada9`, create it off `<start>` instead,
   with no upstream, and switch this checkout to it:

   ```bash
   git switch --no-track -c <name> <start>
   ```

   `<start>` is the commit the run checked, so the branch starts there
   even when the local `<default>` branch is behind, or a later fetch
   moved `origin/<default>`. With no upstream, a plain `git push` never
   targets the default branch. The branch the run started on stays at
   the commit it started on.

   In an epic run, create the branch and the story's worktree together,
   so that the epic run's own checkout stays where it is. The worktree
   is `<path>`. When the epic run started on the default branch itself,
   create them off `<default>`:

   ```bash
   git worktree add -b <name> .workspace/lets-go/worktrees/<name> <default>
   ```

   When it started in a checkout at the default branch on a branch of
   its own, create them off `<start>`, with no upstream, for the same
   reasons as above:

   ```bash
   git worktree add --no-track -b <name> .workspace/lets-go/worktrees/<name> <start>
   ```

   Use the same `<start>` for every story this creates, in every wave,
   even after a fetch has moved `origin/<default>`.

   For a story that
   [Stack the story](references/epic-run.md#stack-the-story) stacked,
   wherever the epic run started, create them off the blocker's branch
   instead, with no upstream, so that a later plain `git push` never
   pushes to the blocker's branch:

   ```bash
   git worktree add --no-track -b <name> .workspace/lets-go/worktrees/<name> origin/<blocker-branch>
   ```

   Creating the branch also fails when a local branch with the
   change's name appeared after [Check the issue](#check-the-issue)
   looked. A branch that appeared
   only on `origin` does not make it fail: the plan step's first push is
   then rejected, and that step fails. If creating the branch fails,
   release the claim. It releases only this session's claim:

   ```bash
   lets backlog release <i> --claim <claim>
   ```

   On `result: not-found`, ask the user to inspect the issue before retrying.
   The result is then `branch-failed`.

It returns one of these results:

- `claimed`: the issue is yours, and the branch exists. It carries the
  claim token and what
  [Glossary preflight](references/glossary-handoff.md#glossary-preflight)
  returned: `no-owned-edits`, or `verified` with the checkpoint commits.
- `taken`: another session has the issue. It carries who has it: the
  names in the claim's `assignees` field.
- `claim-failed`: a write of `lets backlog claim` failed, and no branch
  exists. It carries the claim's `write` field, which names the write
  that failed, its `message` field and, when present, its `claim`
  field: the claim token, for recovery.
- `unresolved` and `checkpoint-failed`:
  [Glossary preflight](references/glossary-handoff.md#what-the-preflight-returns)
  returned it, as its list says.
- `branch-failed`: creating the branch failed. It carries the branch's
  error. When the release prints `result: failed`, it also carries the
  release's `write` field and `message` field. When the release prints
  an `error` field instead, nothing was released, and it also carries
  that error's `message` field.

Return to the part that ran it, with the result.

## The step table

There are six steps: shape, plan, review plan, build, test and review
build. For a change whose delta specs add, change or
remove a requirement, build runs in two
[build rounds](references/terms.md#build-round): build contracts, the
contracts round, then build, the code round. The walk gives each round a
row. The test step runs between the two rounds, in a row of its own: it
commits the change's failing tests, which the code round then makes
pass. For a change whose issue's Kind is Bug, the test step also
reproduces the bug, and it runs even when the change needs no contracts
round. Prose and printed lines use these names. `--name`, file names and
the *Step* column use `shape`, `plan`, `review-plan`, `build-contracts`,
`test`, `build` and `review-build`. `<step>` is one of these. A review
step's own session runs with `--for plan` or `--for build`, the
contracts round runs with `--for build`, and the test step runs with
`--for test`, as [The change's name](#the-changes-name) says.

Shape runs only before the walk, as
[Run the shape step](#run-the-shape-step) says, so this table has no row
for it. Its skill is `lets-shape`, which the prompt that
[Run a step](#run-a-step) writes names, and [Check the issue](#check-the-issue) prints its line. The
walk runs the other five steps and the contracts round. Each runs in a
fresh session, as [Run a step](#run-a-step) says. On `lets-minimal`,
review plan never runs. Build contracts runs on every schema, and is
done without a session for a change that needs no contracts round. Test
runs on every schema too, and is done without a session when no test
step is due: the change's delta specs add, change or remove no
requirement and the change is not a bug, or a task is already ticked.
A change gets a test step exactly when it gets a contracts round, or
when it is a bug. `lets go records` decides whether the change is a bug, from the
`issue_kind: Bug` line that the plan step writes in its `.openspec.yaml`.

Each row says which skill the step runs, which record shows the step
was done, and the line to print when it was done before this run.
`lets go records <name>` prints each record under the row's *Step* key,
and says whether each step is done.
[Walk the step table](#walk-the-step-table) says how to fill the line.

| Step | Skill | Record | Skip line |
|---|---|---|---|
| `plan` | the `lets-plan` skill | The commit that added `tasks.md` | `Skipped plan: the plan is ready, tasks.md committed <date> (<sha>).` |
| `review-plan` | the `lets-review-plan` skill | The section's `Reviewed:` commit | `Skipped review plan: the Plan review in pull request #<pr> says <verdict> for <sha>, committed <date>.` On `lets-minimal`: `Skipped review plan: not in the lets-minimal route.` |
| `build-contracts` | the `lets-build` skill, in its contracts round | The newest commit with a `Lets-Step: build-contracts` trailer since the plan last changed | `Skipped build contracts: contracts committed <date> (<sha>).` When the record is `null`, a fixed line, picked by the same output's `build` answer: `Skipped build contracts: every task is ticked, and no contracts round is on record since the plan last changed.` when it is `true`, and `Skipped build contracts: the delta specs add, change or remove no requirement.` when it is `false` |
| `test` | the `lets-test` skill | The newest commit with a `Lets-Step: test` trailer after the contracts commit, or since the plan last changed when no contracts commit counts | `Skipped test: failing tests committed <date> (<sha>).` When the record is `null`, a fixed line, picked by the same output's `build` answer: `Skipped test: every task is ticked, and no test step is on record since the contracts round.` when it is `true`, and `Skipped test: no test step is due: the delta specs add, change or remove no requirement, or a task is already ticked.` when it is `false` |
| `build` | the `lets-build` skill | The last commit that changed `tasks.md` | `Skipped build: every task is ticked, last task commit <date> (<sha>).` |
| `review-build` | the `lets-review-build` skill | The commit that added the archive's `tasks.md`, and the pull request | `Skipped review build: archived <date> (<sha>); pull request #<pr> is ready for review.` |

### The step lines

The run prints one line for each step, when it settles the step: `Done`
after a `done` report, `Skipped` when the step was done before this run,
and `Failed` after a `failed` report. A step can take an hour, so print
each line as it comes. A line names a step with a space, never a
hyphen.

A `Done` line is one of these. `<date>` is the report's `date`, and
`<evidence>` is its `evidence`, joined with `; `:

```text
Done shape: <date>. <evidence>
Done plan: <date>. <evidence>
Done review plan: <date>. <evidence>
Done build contracts: <date>. <evidence>
Done test: <date>. <evidence>
Done build: <date>. <evidence>
Done review build: <date>. <evidence>
```

A `Skipped` line is the Skip line in the step's row of
[The step table](#the-step-table), filled from the row's record that
`lets go records <name>` prints, as
[Walk the step table](#walk-the-step-table) says. `<date>` is the
commit's author date, as `YYYY-MM-DD`, so a rebase keeps it. Shape has
no row. Its line is:

```text
Skipped shape: #<i>'s packet is complete, last edited <date>.
```

Here `<date>` is the day of the issue's `lastEditedAt` field, from the
`lets backlog thread <i>` result that
[Confirm the packet](#confirm-the-packet) read, as `YYYY-MM-DD`. When
the `lastEditedAt` field is null, the body was never edited: use the day
of the `createdAt` field of the same result. Run no other command for
the date.

When that thread read returned `error: unsupported`, the backlog gives
neither date. Print this line instead:

```text
Skipped shape: #<i>'s packet is complete; the backlog gives no edit date.
```

When every step was already done, all seven lines are `Skipped` lines:
shape's line, then one for each row of the step table.

A `Failed` line is `Failed`, the step's name, a colon and the reason,
`<reason>`, such as:

```text
Failed review build: <reason>
Failed shape: <reason>
```

Shape's line prints at most once for an issue. Print `Done shape` after
a shape step reported `done`, once per run, when this run has not
printed it yet: [Check the issue](#check-the-issue) prints it, for
one issue, or before
[Run the epic](references/epic-run.md#run-the-epic) for the epic it
shaped, or [Run the shape step](#run-the-shape-step) when it stops on
the discovery maps' edits. Print `Skipped shape` once for each issue
whose packet [Check the issue](#check-the-issue) finds complete, and
only when no
shape step ran in this run. So a story that an epic run picks after
its shape step prints neither, even after a lost claim.

### The change's name

`<name>` is the change's name.

A step's session label, `<session>`, names its fresh session and its
files. For build contracts, test and every step but shape, it is
`<name>`, a hyphen and `<step>`. For shape, it is `<shape-name>-shape`: the shape step runs with
`--for shape` and `--name <shape-name>-shape`, such as
`--name idea-fix-letssync-quiet-output-ef93442d-shape`.

`<for>` is the `--for` value that starts the step's own session: `<step>`
for shape, plan, test and build, `plan` for review plan, and `build` for
build contracts and for review build. So the review plan step runs with
`--for plan` and `--name <name>-review-plan`, the contracts round with
`--for build` and `--name <name>-build-contracts`, and the review build
step with `--for build` and `--name <name>-review-build`. The contracts
round reads `delegate.build.guidance` and credits the build model, as
the code round does. Its prompt still comes from
`lets go step-prompt --for build-contracts`, which is a value of
`lets go step-prompt` only. The test step runs with `--for test` and
`--name <name>-test`, reads `delegate.test.guidance` and credits its own
model. Rank its models as usual: `options` lists models outside the
builder's family first. Never pass `--for review-plan` or
`--for review-build`: they start a read-only reviewer, which the review
step's own skill starts.

## Run a step

In an epic run, each stop in this section ends only its story's run, as
[A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
says.

1. Write the prompt. If the folder is missing, create it first:
   `mkdir -p .workspace/lets-go`. Then, from the repo root, run
   `lets go step-prompt` with the step's values. Send its stdout to a
   new file, and move that file onto the prompt file only when the
   command exits 0:

   ```bash
   lets go step-prompt --for <step> --name '<name>' --issue '<i>' \
     --issue-url '<issue-url>' --schema '<schema>' --route '<route line>' \
     --questions <mode> > .workspace/lets-go/<session>-prompt.md.new &&
     mv .workspace/lets-go/<session>-prompt.md.new .workspace/lets-go/<session>-prompt.md
   ```

   A failed command then leaves an earlier round's prompt as it was.
   [The shape step](references/shape.md) reads that prompt to tell one
   idea's answers from another's.

   Quote each value for the shell, in single quotes, and write a `'`
   inside a value as `'\''`: a route line holds `#` and spaces, and an
   idea can hold any character. The values are the ones the run holds
   for the step:
   - **Every step but shape:** the flags above. `<schema>`,
     `<route line>` and `<mode>` are the ones
     [Enter the branch](#enter-the-branch), [Route](#route) and
     [Set the question mode](#set-the-question-mode) set. In a story
     run's child, they are the ones the story prompt gives, as
     [Take up the story run](references/story-run.md#take-up-the-story-run)
     says.
   - **Shape, for an issue:** `--for shape --issue '<i>'`,
     `--issue-url '<issue-url>'`, `--branch '<start-branch>'` and
     `--questions <mode>`, with the `<mode>` that
     [Run the shape step](#run-the-shape-step) set.
   - **Shape, for an idea:** `--for shape --idea '<idea>'`,
     `--branch '<start-branch>'` and `--questions <mode>`. Add `--searched`
     only when
     [Start from an idea](references/shape.md#start-from-an-idea) ran
     its title search, and the search or the user found no match. Then
     `lets-shape` runs no search of its own.
   - **A stacked story:** add
     `--blocker '<blocker>' --blocker-branch '<blocker-branch>' --blocker-pr '<blocker-pr>'`
     to the command of every step of the story, so that a step resumed
     after `needs-input` still sees the prompt's `## Stack` section. A
     story is stacked when
     [Stack the story](references/epic-run.md#stack-the-story) or
     [Take up a started story](references/epic-run.md#take-up-a-started-story)
     returned `stacked` for it, or, in a story run's child, when the
     story prompt holds a `## Stack` section. The three values are the
     ones it carries, or the ones the story prompt's section names. For
     a story that is not stacked, pass none of the three.

   The prompt is all the step gets: it has none of this session's
   conversation. If the command exits non-zero, remove
   `.workspace/lets-go/<session>-prompt.md.new`, show the user the
   command's stderr, name the step, and stop. Get no models and run no
   `lets delegate step run` for the step.
2. Get the step's models from the `lets-choose-model` skill
   ([its file](../lets-choose-model/SKILL.md)), for `--for <for>`,
   naming no author family. Give it the model the user allowed for this
   step, when the user allowed one in this session, as below. The skill
   runs `lets delegate step instructions --for <for>` and ranks the
   listed models. This skill holds no ranking rule of its own.

   The guidance the skill reads comes from `delegate.shape.guidance`,
   `delegate.plan.guidance`, `delegate.build.guidance` or
   `delegate.test.guidance` in the `lets` config. The review plan step
   runs with `--for plan` and reads `delegate.plan.guidance`. Build
   contracts and the review build step run with `--for build` and read
   `delegate.build.guidance`. The test step runs with `--for test` and
   reads `delegate.test.guidance`. `delegate.review-plan` and
   `delegate.review-build` steer the reviewers those steps start, not the
   steps' own sessions.

   Act on the skill's result:
   - **`ranked`:** run the step with its models, as the next action
     says.
   - **`none-listed`:** pass your own family, `gpt`, `claude` or
     `gemini`, as the one model.
   - **`failed`:** show the user the stderr it carries, name the step,
     and stop.
   - **`none-allowed`:** the guidance rules out every listed model. In
     a story run's child, which asks the user nothing, start no session
     and stop as
     [End the story run](references/story-run.md#end-the-story-run)
     says for a guidance that allows no listed model. At the top level
     of a run, put the skill's question to the user, at
     either question mode: it carries no recommendation. Wait for the
     answer, and start no session before it. Then get the models from
     the skill again, giving it the model the user allowed:
     - When the skill returns `ranked`, run the step with its models.
     - When it returns `none-allowed` again, the answer named no listed
       model. Put the skill's new question, which names the rejected
       answer, to the user, and wait again.

     The answer holds for this step's rounds in this session only:
     action 7 of [Relay the questions](#relay-the-questions) gives the
     same model to the skill again for the step's next round, and asks
     the user nothing. Write the answer to no file and change no config.
     At any later step where the skill returns `none-allowed`, ask
     again.
3. Run the step with one `--model` per ranked option, best first. An
   earlier run may have left answers for this step. When
   `.workspace/lets-go/<session>-answers.yaml` exists before the
   step's first round, and holds at least one pair, add
   `--answers-file` with that file to the first round, as in
   [Relay the questions](#relay-the-questions). An empty or unreadable
   file counts as absent.

   ```bash
   lets delegate step run --for <for> --name <session> \
     --prompt-file .workspace/lets-go/<session>-prompt.md \
     --effort high --model <first> --model <second> \
     > .workspace/lets-go/<session>-report.json 2> .workspace/lets-go/<session>-meta.txt
   ```

4. Act on its exit code:
   - **0**: the report file holds the report, one JSON line.
   - **3**: no fresh session can run here, for example because no
     resolver started one, or every model was refused. When the meta
     file names a saved prompt, take the
     [subagent step](references/subagent.md#run-a-step-in-a-subagent).
     When it names none, show the user the meta file, name the step, and
     stop.
   - **Anything else**: show the user the meta file, name the step, and
     stop. Do not run the step again.

## Read the report

In an epic run, each stop in this section ends only its story's run, as
[A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
says.

Read `outcome` from `.workspace/lets-go/<session>-report.json`.

A shape step's `done` report must name what it shaped. Its first
evidence line is one of these:

- `issue #<i>: <title>`: one issue, `<i>`.
- `epic #<parent>: <title>`: the parent issue of a discovery, and
  `<parent>` is its number. Each `story #<story>: <title>` line after it
  names one story, in the order discovery created them.

When the first line is in neither form, the report is `failed`, and its
reason is that the shape step named no issue. When it is an `epic` line
and no `story` line follows, the report is `failed`, and its reason is
that the shape step named no story.

Once shape reports `done` or `failed`, remove the step's answers
file, `.workspace/lets-go/<shape-name>-shape-answers.yaml`. Nothing resumes a
finished shape. A later idea, or a second shape of the same issue, must
start with no answers.

On `done` or `failed`, when the step ran for an epic `#<i>` whose
`Input:` line names another input, remove that input's answers file
too: the `answers` that `lets go shape-name` prints for that input.
Run it as
[Find the input's discovery](references/shape.md#find-the-inputs-discovery)
says: `--issue` with the issue's number, or `--idea` with the idea.
When it exits non-zero, that input has no answers file: remove nothing
for it, and go on. A stopped round of that input leaves its answers, and
[Find the input's discovery](references/shape.md#find-the-inputs-discovery)
would find them when the run goes back to
[Check the issue](#check-the-issue), and stop the run. On
`needs-input`, remove neither file: the next round needs them.

On `done` with an `epic #<parent>` line, also remove the epic's own
answers file, whatever input the step ran for: the `answers` that this
prints, `.workspace/lets-go/issue-<parent>-shape-answers.yaml`.

```bash
lets go shape-name --issue <parent>
```

The discovery of `#<parent>` has finished, but a
stopped round of `lets-go #<parent>` may have left answers there, and
the lookup back in [Check the issue](#check-the-issue) would find them
and stop the run.

- **`done`**: after shape, go on as
  [Run the shape step](#run-the-shape-step) says. After any other step,
  check the report against the records first. The step may have changed
  any of them, so the output from before the step cannot answer. Run
  `lets go records <name>` again, and act on it as the
  [walk](#walk-the-step-table) does before its first row: its three
  stops come first. Then read the row's answer from `done` in this
  output:
  - **`true`:** print the step's `Done` line, as
    [The step lines](#the-step-lines) says, and go on to the next row of
    the walk.
  - **`false`:** the step failed. Its reason is
    `the step reported done, but lets go records <name> says it is not done`.
    Go on as for `failed`, below.
- **`needs-input`**: [relay its questions](#relay-the-questions). In a
  story run's child,
  [pass them up](references/story-run.md#pass-the-questions-up)
  instead.
- **`failed`, for shape**: there is no branch yet. Print shape's
  `Failed` line, as [The step lines](#the-step-lines) says. Say to run
  `lets-shape` on the idea, or on `#<i>`, and name no branch. Stop.
- **`failed`**: print its `Failed` line, as
  [The step lines](#the-step-lines) says. The walk ends here. Name the
  step and the branch `<name>`, and say that running `lets-go` again on
  that branch carries on from the first unfinished step. The step may
  have opened the pull request, so look for it again:

  ```bash
  gh pr view <name> --json url --jq .url
  ```

  When it finds one, print the pull request's URL. When it finds none,
  print no URL, and say that the branch has no pull request yet. Stop.
  Never run a failed step again. In a story run's child, print the
  `Failed` line, then end as
  [End the story run](references/story-run.md#end-the-story-run) says,
  with no URL.

## Relay the questions

In an epic run, each stop in this section ends only its story's run, as
[A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
says.

The answers go in `.workspace/lets-go/<session>-answers.yaml`, one
file per step.

1. If any question's exact text is already in that file, the step did
   not read its answers. Say that the step asked a settled question
   again, name the step, show the user the report, and stop.
2. Count the step's `needs-input` reports in this run, this one
   included. The count is per step and per run: a new run, or another
   step, starts again at none.
3. For the code round, the build step, before its sixth `needs-input`
   report in this run: when a question holds a `dispute` key, the build
   agent disputes a test writer's test. Before you relay anything,
   [run a dispute round](#run-a-dispute-round) for each such question,
   at either question mode. That section says which questions remain
   for the actions below, or runs the build step again itself when none
   remain. From the code round's sixth report, run no dispute round: a
   question with a `dispute` key goes to the user, as every other
   question of that report does. Ignore a `dispute` key on a question
   from any other step.
4. From the step's sixth `needs-input` report in this run, relay every
   question of the step as at `ask`, whatever `<mode>` is: ask the user
   each one, show the `recommendation` as the suggested answer, and
   write the answer as the user gave it, with no marker. Before the
   first such question, print this line once:

   ```text
   Questions: ask for the rest of this step, because it asked for input five times.
   ```

   The settled-question stop above still holds.

5. Otherwise, go through the questions in the report's order, as
   `<mode>` says:
   - **At `auto`, with a `recommendation`**: take it as the answer.
     Say which question you answered, and the answer you gave. Write the
     answer as the recommendation followed by
     ` (lets-go accepted the step's recommendation; the user did not
     decide)`.
   - **At `auto`, without one**: ask the user that question alone.
     Wait for the answer before the next question. The build step's
     question about a test writer's test, a disputed test or an
     untested requirement, is one of these: it never carries a
     recommendation, so the user answers it at either mode. A disputed
     test reaches the user only after its dispute round, or from the
     code round's sixth report.
   - **At `ask`**: ask the user every question, one at a time. Show the
     `recommendation`, when there is one, as the suggested answer. Wait
     for each answer before the next question. Write the answer as the
     user gave it, with no marker, even when they took the
     recommendation: the step records it as the user's.
6. Append each pair, in order, to the answers file. It is a YAML list of
   `question` and `answer` mappings, and keeps the pairs of earlier
   rounds. Quote each value, so YAML keeps it whole:

   ```yaml
   - question: "Which schema should the change use?"
     answer: "lets-minimal (lets-go accepted the step's recommendation; the user did not decide)"
   - question: "Do you confirm the ledger?"
     answer: "yes"
   ```

7. [Run the step](#run-a-step) again with the same prompt file. Add
   `--answers-file .workspace/lets-go/<session>-answers.yaml` to
   `lets delegate step run`. Get the models from the `lets-choose-model`
   skill again, as action 2 of [Run a step](#run-a-step) says. When the
   user allowed a model for this step after `none-allowed`, give the
   skill that model again, and do not ask the user again. Exit 3 goes to
   the subagent step as before.

A step's rounds go on until its report is `done` or `failed`. From
its sixth `needs-input` report, the user answers its questions, as the
limit above says.

## Run a dispute round

In an epic run, each stop in this section ends only its story's run, as
[A stop in an epic run](references/epic-run.md#a-stop-in-an-epic-run)
says. In a story run's child,
[Pass the questions up](references/story-run.md#pass-the-questions-up)
runs this section, and a failed round ends the child as that section
says.

Read this when the code round's `needs-input` report holds a question
with a `dispute` key, as [Relay the questions](#relay-the-questions)
says. A [dispute round](references/terms.md#dispute-round) sends a test
that the build agent disputes back to the
[test writer](references/terms.md#test-writer) once, before the user is
asked. The test writer settles it from the specs: it changes the test,
keeps it with a reason, or finds a gap in the specs. Run the round at
either question mode, and ask the user nothing before it. Never answer
a disputed test's question yourself: it carries no recommendation.

Take each question that holds a `dispute` key, in the report's order,
one round at a time. For that question, `<question>` is its `question`
text, and `<test>` and `<file>` are its dispute's `test` and `file`.
The build step's session is `<name>-build`, so its report is
`.workspace/lets-go/<name>-build-report.json` and its answers file is
`.workspace/lets-go/<name>-build-answers.yaml`.

### Start the round

The round's session is `<name>-test-dispute`: wherever
[Run a step](#run-a-step) or the
[subagent step](references/subagent.md#run-a-step-in-a-subagent) names
`<session>`, use `<name>-test-dispute`, so the round's prompt, message
and report never overwrite the build step's or the test step's.

1. Write `<question>` to `.workspace/lets-go/<name>-test-dispute.md`,
   with your file writing tool, not with a shell command: quotes and
   backticks in the question would break the command.
2. Write the prompt for the test step, as [Run a step](#run-a-step)
   writes a prompt, with the run's values for the test step, the stack
   flags when the story is stacked, and `--dispute-file`:

   ```bash
   lets go step-prompt --for test --name '<name>' --issue '<i>' \
     --issue-url '<issue-url>' --schema '<schema>' --route '<route line>' \
     --questions <mode> --dispute-file .workspace/lets-go/<name>-test-dispute.md \
     > .workspace/lets-go/<name>-test-dispute-prompt.md.new &&
     mv .workspace/lets-go/<name>-test-dispute-prompt.md.new .workspace/lets-go/<name>-test-dispute-prompt.md
   ```

   If the command exits non-zero, act as [Run a step](#run-a-step)
   says for a prompt that cannot be written, and name the dispute
   round as the step.
3. Print this line:

   ```text
   Dispute round: the build step disputes <test> in <file>; sending it to the test writer.
   ```

4. Run the session as [Run a step](#run-a-step) runs the test step,
   from its action 2: the models from the `lets-choose-model` skill for
   `--for test`, the same actions on its result, and the same exit-code
   rules, with exit 3 going to the
   [subagent step](references/subagent.md#run-a-step-in-a-subagent).
   Give no `--answers-file`, even when a file of that name exists:

   ```bash
   lets delegate step run --for test --name <name>-test-dispute \
     --prompt-file .workspace/lets-go/<name>-test-dispute-prompt.md \
     --effort high --model <first> --model <second> \
     > .workspace/lets-go/<name>-test-dispute-report.json 2> .workspace/lets-go/<name>-test-dispute-meta.txt
   ```

### Act on the round's outcome

1. Run `lets go records <name>`, and act on it as the
   [walk](#walk-the-step-table) does before its first row: its three
   stops come first.
2. Compare the `commit` of its `test` record with the one in the latest
   output of `lets go records <name>` from before the round. When they
   differ, the round failed with the reason
   `the dispute round moved the test record`: its commit carries a
   `Lets-Step: test` trailer, and a new run would read it as the test
   step's commit. Fail the round as action 4 says, and in the stop also
   name the commit that the `test` record now names, and say to take
   that commit off the branch before running `lets-go` again.
3. Read `.workspace/lets-go/<name>-test-dispute-report.json`. When its
   `outcome` is `done`, act on its first evidence line:
   - **`test changed: commit <sha>`:** print
     `Dispute round: the test writer changed <test> in commit <sha>.`
     Append to the build's answers file the pair of `<question>` and
     `The test writer changed the test in commit <sha>. (the test writer settled this in a dispute round; the user did not decide)`.
   - **`test kept: <reason>`:** print
     `Dispute round: the test writer kept <test>: <reason>`
     Append to the build's answers file the pair of `<question>` and
     `The test writer kept the test: <reason> (the test writer settled this in a dispute round; the user did not decide)`.
   - **`gap in the specs: <note>`:** print
     `Dispute round: the specs leave a gap for <test>; the question goes to the user.`
     In `.workspace/lets-go/<name>-build-report.json`, replace that
     question with one whose text is `<question>`, a blank line, and
     `The test writer found a gap in the specs: <note>`, with no
     `recommendation` and no `dispute`. That question goes to the user,
     at either question mode, and you write the user's answer with no
     marker. The gap line tells the build agent that the test has had
     its round.

   Append the pairs as [Relay the questions](#relay-the-questions)
   does: a YAML list that keeps the pairs of earlier rounds, each value
   quoted.
4. The round failed when its report is `failed` or `needs-input`, or is
   `done` with a first evidence line that starts with none of the three
   above. Print `Failed dispute round: <reason>`, with the report's
   `reason`, or, for a `needs-input` or `done` report, the reason
   `the dispute round named no outcome`. Then stop as
   [Read the report](#read-the-report) stops on a `failed` report from
   the build step: name the build step and the branch `<name>`, say
   that running `lets-go` again on the branch carries on from the first
   unfinished step, and print the pull request's URL when there is
   one. Run no other dispute round and no build step.

### After the rounds

When every question of the report held a `dispute` key, and each
round ended with a changed or a kept test, every question is settled.
Run the build step again, as action 7 of
[Relay the questions](#relay-the-questions) says, with
`--answers-file .workspace/lets-go/<name>-build-answers.yaml`.

Otherwise, some questions remain: each question with no `dispute` key,
and each question that a gap replaced. Read them again from
`.workspace/lets-go/<name>-build-report.json`, in its order. Relay them
as action 5 of [Relay the questions](#relay-the-questions) says, append
their pairs as its action 6 says, and run the build step again as its
action 7 says. In a story run's child,
[Pass the questions up](references/story-run.md#pass-the-questions-up)
says what to do after the rounds instead.

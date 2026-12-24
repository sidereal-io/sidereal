---
name: lets-shape
description: Shape an idea into backlog issues, or prepare one bug, chore or story for planning. Use to split or prioritize work, fit a request into the backlog, or resume or revise discovery. Discovery records the people the product serves and their journeys; each issue describes work that lets-go can take next.
---

# Let's shape

Turn the user's request into work the backlog can hold. For a large idea,
discovery identifies the people the product serves (personas), maps their
paths through it (journeys), sets priorities and splits the work into
stories.
For one bug, chore or small story, prepare that issue on its own. Run every
command below from the repo root.

Start with [Locate the discovery](#locate-the-discovery). It checks the
project and selects the right path:

- [Shape one issue](#shape-one-issue) for one bug, chore or small story.
- [The phases](#the-phases) for a new discovery.
- [Resume mode](#resume-mode) for unfinished discovery.
- [Revision mode](#revision-mode) to update an existing map and backlog.

[The backlog](#the-backlog) gives the commands those paths use to write
issues. Read
[Glossary handoff](#glossary-handoff) when shaping finishes; it first checks
whether this run has glossary edits to carry forward.

**Discovery plans; it does not build.** Read files, search code and
investigate the codebase. Never write application code, and never create a
change. Discovery writes the map, issues, and agreed project-owned glossary
definitions: no roadmap, release plan or changelog.

- `openspec/discovery.md` — the living map: personas and journey map
  ([templates/discovery-template.md](templates/discovery-template.md)). It
  outlives every run; see [The map](#the-map). In a repository with several
  products, each product has a map of its own, and this file lists them; see
  [Pick the map](#pick-the-map).
- GitHub issues — one **parent issue** per discovery run, and the stories
  ([templates/issue-template.md](templates/issue-template.md)).

Changes are created later, one at a time, by `lets-go`.

**The input is read-only.** A discovery run starts from an input: a PRD or
vision file, a GitHub issue, pasted text, or just conversation. Read it.
Never create, edit or restate it in a file. The run records what it decides
in its parent issue: the confirmed scope, the priorities and the Won't
calls. The one exception is an empty epic: an epic with no sub-issues,
open or closed. It is its own parent, so Ingest rewrites its body, and
keeps the old body word for word in `## Original description`, as
[Phase 1: Ingest](#phase-1-ingest) says.

**This is a stance with a light structure.** The phases below give the
conversation a shape. They are not a script. Revisit an earlier phase when
new information arrives, and confirm with the user before you move to the
next.

Read [Plain language](references/plain-language.md) before writing.
Use it for questions, the discovery map and issue packets. Each must give
its next reader enough context to decide or act.

## The backlog

The backlog is the GitHub Project linked to this repository. `lets backlog`
reads and writes it: run its commands to create or edit an issue, put it on
the backlog, set its fields, parent, blockers and assignee, mark a discovery
parent, read the discovery parents and the whole backlog, and close a
superseded story. Never run `gh` for any of these.

Kind, Priority, Size and Status are fields on the backlog. `lets backlog`
accepts only these values:

| Field | Values |
|---|---|
| Kind | `Epic`, `Story`, `Bug`, `Chore` |
| Priority | `Must`, `Should`, `Could`, `Wont` |
| Size | `XS`, `S`, `M`, `L`, `XL` |
| Status | `Todo`, `In Progress` |

An issue is shaped when Kind, Priority and Size are set. Status `Todo`
says nobody has taken it. Give a story, bug or chore `--status Todo`
whenever you create or reshape it; the Project's workflows and `lets-go`
move it on from there. The glossary documentation Chore is the sole
exception: it gets `--assign-self --status 'In Progress'`, as [Set up a
documentation pull request](#set-up-a-documentation-pull-request) says. An
epic gets `--kind Epic` and nothing else.

### Check the backlog first

Before your first question, run `lets backlog where`. It prints one JSON
object:

- **A result:** keep its `issuesUrl` field, the address of the page that
  lists the repository's issues. A discovery map links issues through it.
- **`error: no-backlog`:** say to run the `lets-setup-backlog` skill, and
  stop.
- **`error: several-backlogs`:** list each Project's title and URL, from its
  `projects` field. Ask the user to unlink all but the backlog, and stop.
  Never pick one yourself.
- **Any other error,** or a usage error: show its `message` field, or what
  it printed, and stop.

### Write an issue

Write each issue with one command. The command makes its writes itself, in
a fixed order, with Status last, so an issue is never Todo before its
parent and its blockers are set. Write the body to a file in `.workspace/`
first, and pass the file with `--body-file`. Quote a title or a value that
holds a space, such as `--status 'In Progress'`.

- **A new issue:** `lets backlog create --title '<title>' --body-file <file> --kind <kind>`,
  with `--priority <priority>`, `--size <size>`, `--status <status>`,
  `--parent <key>`, `--blocked-by <key>,<key>` and `--assign-self` as the
  issue needs them, and `--discovery-parent` for a discovery parent only,
  as [Phase 1: Ingest](#phase-1-ingest) says. Before it creates anything,
  it looks for an issue in this repository with exactly that title, open
  or closed.
- **An existing issue:** `lets backlog edit <key>`, with `--title '<title>'`,
  `--body-file <file>` and the same options as `create`. It writes only
  what its options name, so a body change alone leaves the title and every
  field as they are.
- **An existing issue that is not on the backlog yet:** `lets backlog add <key>`.
  It sets no field.

`--parent` and `--blocked-by` take issue keys, such as `52` for `#52`.

`--discovery-parent` gives the issue the discovery-parent mark, right after
the issue's create or edit. The mark is what makes an issue a discovery
parent: `lets backlog parents` lists every open issue that carries it. It
alone is enough for `edit`, and nothing removes it.

### Read the result

`create`, `edit` and `add` print a `result` field:

- **`result: created`, `result: edited` or `result: added`:** the write is
  done. For `create` and `edit`, the `key` field names the issue in later
  commands, and the `label` field is how to show it to the user, such as
  `#390`.
- **`result: found`:** `create` found one issue with exactly that title,
  and reused it. It kept that issue's title and body, and made the other
  writes, but gave it no discovery-parent mark. Tell the user the issue
  already existed and that lets reused it, naming its `label` field. For a
  discovery parent, go on as [Phase 1: Ingest](#phase-1-ingest) says.
- **`result: several`:** two or more issues have that title, and nothing
  was written. List the issues in its `issues` field, and ask the user
  which one is this work. Write nothing until they answer.
  - When they name one, run `lets backlog edit <key>` on it with every
    option of the `create` except `--title`, `--body-file` and
    `--discovery-parent`, so the issue keeps its title and body, and gets
    no mark before Ingest checks it. Then go on with that key, as after
    `result: found`: for a discovery parent, Ingest marks it only when it
    is this run's open parent.
  - When they name none, ask for another title, and run `create` again
    with it.
- **`result: failed`:** a write failed, and the writes after it did not
  run. Stop. Tell the user which write failed, from its `write` field, and
  the backend's error, from its `message` field. When the `key` field is
  present, the issue exists. To retry, run the same command again: a
  retried `create` finds the issue it made. Never search for the issue
  yourself, and never create it another way.
- **An `error` field:** `lets backlog` could not answer, and wrote nothing,
  such as `error: not-found` for a key that names no issue. Show its
  `message` field, and stop.

### Read the discovery parents

A discovery parent is an open issue that carries the discovery-parent mark.
Its body keeps the run's status line, its `Input:` line and its `Map:` line.
Read the parents with `lets backlog parents`. It prints one JSON object:

- **An `error` field:** stop, and write nothing more. On
  `error: no-backlog`, say to run the `lets-setup-backlog` skill. On any
  other error, show its `message` field. Never go on as if the read found
  no parent: a run that cannot list the parents could start a second
  discovery for an input that has one.
- **A result:** the `parents` field lists the discovery parents. Read each
  entry's `body` field, its `label` field and its `title` field.

An issue that `parents` does not list is not a discovery parent, whatever
its body holds: never resume, finish, retarget or edit it as one. The only
exceptions are Ingest's two writes that give an issue the mark, as
[Phase 1: Ingest](#phase-1-ingest) says. Older parents, written before the
mark existed, lack it. Ask nothing about them here: the `lets-setup-backlog`
skill's check offers to mark them.

### Read the backlog list

`lets backlog list` prints the issues of the repository, open and closed, a
page of at most 100 at a time, with no bodies. Each entry has a `key`
field, a `label` field, a `title` field, a `url` field, a `state` field, a
`closedAs` field, an `assignees` field and a `parent` field. Read every
page before you act on the list:

1. Run `lets backlog list`.
2. While the page's `next` field is not null, run
   `lets backlog list --after <key>`, with the `next` field of the page
   before as `<key>`.
3. Stop at the first page whose `next` field is null. That page is the
   last.

To find the issues whose body names a term, run
`lets backlog list --match <term>`, with one `--match` for each term, such
as `lets backlog list --match 'lets backlog waves' --match waves.ts`. Each
entry's `matches` field names the terms its body holds. Read every page of
it the same way: run the same command with `--after <key>` added, until a
page's `next` field is null. Read each issue it returns in full with
`lets backlog item <key>`.

When any of these commands exits with a code other than 0, stop, and cut
no story. Show its `message` field when it printed one, and what it wrote
to stderr when it printed nothing. Never go on as if the backlog were
empty or the page were the last. Save no list to a file, run no script
over it, and pipe no output into `jq`.

## The stance

- **Curious, not prescriptive.** Ask the questions the input raises.
- **Visual.** Draw journey flows and priority tables.
- **Grounded.** Explore the codebase, and annotate the plan with what exists
  today.
- **Adaptive.** Follow a thread, and change course when new information
  arrives.
- **Outcome-oriented.** Converge on concrete output: the map and the issues.
- **One phase at a time.** Confirm each phase before the next.
- **Checkpointed.** Write every confirmed phase at once, so the session can
  stop and resume at any phase boundary.

## The map

The run's map describes the people the product serves and the paths they
take through it. It is not a record of runs. Many runs edit the same map, so
its size follows the number of personas and paths, never the number of runs.
Every run keeps these rules:

- **Personas are durable.** A persona entry reads the same before and after
  any single epic ships. *Pain today* is the person's real-world problem
  without a good tool; *Success looks like* is the lasting outcome they
  want. Neither names code, milestones, or epics. Edit a persona only when
  facts about the person change.
- **Personas sit in audience groups.** Under `## Personas`, one `###`
  heading per audience — typically `People who use <product>` and `People who build <product>` — and one `####` entry per persona. Omit a group that
  has no personas. `## Journey Map` uses the same groups.
- **One journey per distinct path.** Personas who walk the same stages share
  one journey, named for all of them, with an *Implication* note saying what
  that means for the build. A stage only some of them reach stays in the
  shared journey and names whose it is, such as `Bump pins (Mo)`. A persona
  gets its own journey only when most of its stages differ.
- **A journey shows the full path.** Map every stage the persona goes
  through, not only the part this run's input covers. Draw future stages
  only from sources the project already has (vision, architecture docs,
  decision records); do not invent them.
- **Annotations show present status only.** A `supported` stage links no
  issues — the code is the evidence. A `partial` or `gap` stage links only
  the open issues that close it. A `gap` with no link is known but
  unplanned.
- **A freshness line dates the annotations.** The Journey Map opens with
  `Stage status checked against the code on YYYY-MM-DD.` Update it whenever
  you re-check stages.
- **Epic scope stays out.** A run's scope, exit criterion, and "what this
  release covers" go in its parent issue, never in the map. No section,
  heading, or persona is named for a milestone or epic.
- **Finished journeys stay.** A journey whose stages are all `supported`
  stays in the map; it still shows what the product does. Only a path that
  no longer applies is removed.
- **Removal is recorded.** Remove a persona or journey that no longer
  applies, and note the removal and its reason in the current run's parent
  issue.

## Locate the discovery

At the start:

1. Run `openspec list --json` and take the OpenSpec root from `root.path`.
   It must be this repository's root, or a directory inside it: `openspec list` answers with the nearest root, which can be a parent of the
   repository. If it is outside, stop and say the project has no OpenSpec
   root. Use the resolved root everywhere below, never a bare `./openspec/`.
2. Read `<root.path>/openspec/config.yaml` (or `config.yml`) if it exists.
   Its `context` and `rules` are constraints for you to follow, not content
   to reproduce. Read [Domain language](references/domain-language.md) and
   resolve the shared glossary from that root and context. Load ancestor and
   affected-scope glossaries as capabilities emerge, before using their
   terms.
3. Check the backlog, as [Check the backlog first](#check-the-backlog-first)
   says. The map's links need its `issuesUrl` field.
4. Read the discovery parents, as
   [Read the discovery parents](#read-the-discovery-parents) says. The
   input is what the user, or the skill that runs this one, brings: an
   idea in words, a file, or an issue `#<i>`. The answers are those this
   run already has: the ones the user gave in this session, or the
   `## Answers` section of a resumed step.
5. Pick the path. The first of these that matches wins:
   1. **An open parent issue is this input, or its `Input:` line names it.**
      From `lets backlog parents`, keep each entry of its `parents` field
      whose `Input:` line, read from its `body` field, names this input:
      `#<i>` or the issue's URL for an issue, the path for a file, or the
      idea word for word. When the input is an issue `#<i>` that is itself
      an entry of the `parents` field, it is a parent: keep it too. Then
      look at each one's status line:
      - It says `Discovery status: in-progress`: run
        [Resume mode](#resume-mode) on it.
      - It has no status line, and the answers confirmed its Phase 5 story
        table: Finalize has started on it, because Finalize removes the
        status line before it asks its own questions. Finish
        [Phase 6: Finalize](#phase-6-finalize) on it, from where the
        answers leave off, including the glossary handoff.

      Drop a parent in neither state, such as an open epic whose
      discovery finished. When several parents are left, list them and
      ask the user which one, as a confirmation question with no
      recommendation. Never pick one yourself. When none is left, go on to the next item. Start no
      second discovery for an input that already has a parent.
   2. **The input is an empty epic.** For an issue input `#<i>`, read
      `lets backlog item <i>`. It is an empty epic when its `kind` field is
      `Epic` and both its `subIssues` field and its `closedSubIssues`
      field are empty: the
      epic has no sub-issues, open or closed. Run discovery from
      [Phase 1: Ingest](#phase-1-ingest) with the epic as its parent. Ask no `Run discovery on it?`, and do not size the work. Making the
      issue an epic already decided to split the work, and the user
      still confirms the epic's new text at Ingest. An epic with a
      closed sub-issue is not empty: go on to the next item.
   3. **The answers already answer the discovery question.** Follow
      [Ask about discovery](#ask-about-discovery) with that answer, and ask
      it no second time: yes runs discovery from
      [Phase 1: Ingest](#phase-1-ingest) with this input, and anything else
      stops. Do not size the work again.
   4. **The input plainly holds a large idea**, such as a PRD or a
      vision. [Ask about discovery](#ask-about-discovery) before any other
      question.
   5. **Any other input**, such as one bug, chore or small story, or an
      issue to shape: [Shape one issue](#shape-one-issue). Its sizing
      decides whether the work is too large for one issue.
   6. **No input.** From `lets backlog parents`, keep each entry of its
      `parents` field whose `body` field says
      `Discovery status: in-progress`, and run
      [Resume mode](#resume-mode) on it. If more than one is kept, list
      them and ask the user which to resume, or whether to start a new
      run. Never pick one yourself. When none does, run every phase if
      `<root.path>/openspec/discovery.md` does not exist, and
      [Revision mode](#revision-mode) if it does.

   When the user brings an input, never resume or finish a parent whose
   `Input:` line names another input, unless the input is that parent.
   Never resume or finish an issue that `lets backlog parents` does not
   list in its `parents` field.

If any of these fails, stop and show the error. Never write the map anywhere
but the resolved root.

### Ask about discovery

The work is too large for one issue when it is Size L or XL, or when the
input plainly holds a large idea. Then ask the user this question, with
the recommendation `yes`. For a large idea that has no Size yet, say `L`.

`The work is Size <L or XL>, too large for one issue. Run discovery on it?`

Start no discovery before the answer.

- **Yes:** run discovery from [Phase 1: Ingest](#phase-1-ingest) with the
  input, and every phase to Finalize, including the glossary handoff.
  When [Shape one issue](#shape-one-issue) found tentative meanings,
  record them in the parent issue when Ingest writes it.
- **Anything else:** stop, and say that the work is too large for one
  issue and discovery was declined. Create no issue and no glossary
  definition.

## Pick the map

Each run reads and writes one discovery map: the run's map. Ingest picks it
before its first write. Revision mode picks it before its step 1, from what
the user brings. Write no map until the run's map is settled.

1. Read `<root.path>/openspec/discovery.md`. When it does not exist, or it
   has no `## Products` heading, the repository has one product, and that
   file is the run's map. Ask no question about products, unless the idea
   is a separate thing the repository delivers, apart from the map's
   product. A new persona or a new journey of the same product asks
   nothing. When the idea is a separate thing, ask whether it belongs to
   the map's product or to a new product. A new product goes to [Add a
   second product](#add-a-second-product).
2. When it has a `## Products` heading, it is the root map. Each row of its
   table names a product, what it covers and the path to its map. When the
   idea clearly fits one listed product, use that product's map. When you
   cannot tell, ask which product the idea belongs to, offering each listed
   product and a new product. A new product goes to [Add a later
   product](#add-a-later-product).
3. Name the run's map to the user every time, such as
   `This run uses openspec/discovery/web-shop.md.`, so they can catch a
   wrong pick.

The question about which product an idea belongs to, and the question that
moves the map for a second product, are confirmation questions, with no
recommendation: the user decides them, so `lets-go` at `auto` puts them to
the user.

### Add a second product

When the idea belongs to a new product, and the repository has one product:

1. Propose kebab-case names for both products, from the map's title and
   the idea, such as `web-shop` for `Discovery: Web shop` and `warehouse`
   for a warehouse app.
2. Find the parents the move retargets. Read the parents as
   [Read the discovery parents](#read-the-discovery-parents) says, and keep
   each entry of the `parents` field whose `body` field has no `Map:` line
   or says `Map: openspec/discovery.md`. Retarget no issue that the
   `parents` field does not list. When the read returns an `error` field,
   show its `message` field and stop: ask no move question, and move
   nothing.
3. Show the user the move: the existing map's new path,
   `openspec/discovery/<first-product>.md`, the root's table of contents
   with a row for each product, and each parent the move retargets, by its
   `label` field and its `title` field, or that there is none. Ask whether
   to make it, as a confirmation question with no recommendation. On a no,
   keep `openspec/discovery.md` as the run's map, and move nothing.
4. On a yes, run `lets backlog parents` again, and keep the parents to
   retarget as in step 2. When they differ from the ones the question
   listed, write nothing, and ask the move question again with the new
   list. Otherwise write the files before you touch any issue:
   1. Move the map to `openspec/discovery/<first-product>.md`, with a plain
      file move, not `git mv`, so nothing is staged.
   2. Write `openspec/discovery.md` from
      [templates/discovery-root-template.md](templates/discovery-root-template.md),
      with a row for each product.
   3. Create `openspec/discovery/<new-product>.md` from
      [templates/discovery-template.md](templates/discovery-template.md).
      It is the run's map.
5. Retarget each parent the question listed. Give each one
   `Map: openspec/discovery/<first-product>.md`, beside its `Input:` line,
   with `lets backlog edit <parent> --body-file <file>`. When an update fails,
   stop, and name each parent you have not retargeted. A later Resume or
   Finalize repairs it, as [Resume mode](#resume-mode) says.

### Add a later product

When the idea belongs to a new product, and the root already lists two or
more products, nothing moves:

1. Propose a kebab-case name for the product, from the idea. When
   `openspec/discovery/<product>.md` already exists, say the name
   is taken, ask for another, and write no file.
2. Ask whether to add it, as a confirmation question with no
   recommendation. On a yes, add the product's row to the root's
   `## Products` table, and create `openspec/discovery/<product>.md` from
   [templates/discovery-template.md](templates/discovery-template.md). It is
   the run's map. Change no other product's map.

### Read the parent's map

Resume mode and Finalize take the run's map from the parent issue's `Map:`
line, not from the idea:

1. With one product, a parent with no `Map:` line means
   `openspec/discovery.md`.
2. In any repository, when the file the `Map:` line names does not exist,
   write no map and create no file. Say the file is missing. Say that it
   may be on a branch this checkout does not have yet, or may have been
   discarded, and that choosing a product cannot bring back its phases. Say
   to bring the map into this checkout, or correct the parent's `Map:`
   line. Then stop.
3. When the root lists products, a parent with no `Map:` line, or one that
   says `Map: openspec/discovery.md`, points at the root, which holds no
   journeys. Write no map, and ask the user which product the parent
   belongs to, offering each listed product, as a confirmation question
   with no recommendation. On the answer, write that product's `Map:` line
   to the parent with `lets backlog edit <parent> --body-file <file>`, and go
   on with that map.

Write the phases to the run's map only. The one edit a run makes to another
product's map is the link that replaces a shared persona's entry, as
[Phase 2: Personas](#phase-2-personas) says.

## Develop the vocabulary

Use the shared reference in discovery, revision, resume and single-issue
shaping. Before writing a packet that relies on a term, compare its meaning
with established vocabulary. For example, distinguish an authentication
Session from an existing game Session with the user. Keep unresolved terms
and candidate meanings explicitly tentative in the shaping issue.

Propose meaning and the narrowest scope covering actual uses, checking
ancestor definitions and siblings. Order used by checkout and fulfillment
belongs in their common scope; Checkout attempt used only by checkout stays
local. Confirm meaning and scope with the user, then write the accepted
entry immediately to its authoritative glossary. In single-issue shaping,
confirm and write only after [step 6](#shape-one-issue) sizing passes.
Subsequent packets use that agreed concept. Qualify conflicting local
meanings rather than silently overriding shared ones; move newly shared
definitions and update references without duplicate authoritative copies.
A stale declared glossary path must be reported and resolved before
dependent discussion continues.

## Preserve glossary edits between sessions

Before the first glossary write, record the starting branch and full commit,
working-tree and index status, and the original contents (or absence) of
each affected path in `.workspace/<run>-glossary-handoff.md`. Check each
additional path before writing it. Track exactly which edits this shaping
run owns. If a glossary already has user edits, resolve ownership with the
user before touching it. Separate or preserve those edits first; never
include them in an owned checkpoint merely because they share a path.
A checkpoint's base must contain the baseline needed to reproduce its patch.

At every confirmed phase checkpoint with glossary changes:

1. Inspect the owned diff against its baseline and the staged diff. Commit
   only owned glossary paths as a separate `docs:` unit. Use explicit paths
   (including new files); never `git add -A` or commit unrelated staged
   work.
   From the default branch, first create a holding branch named for the
   shaping issue from the recorded starting commit. Continue shaping there;
   subsequent checkpoints extend the same branch. Check branch existence
   before creation and never reset a branch to reuse its name.
2. If shaping began on an existing change branch, keep glossary checkpoints
   there as separate `docs:` commits. Do not create a holding branch from
   unrelated implementation history. Record each exact owned commit and its
   parent, so build imports only glossary commits with available context.
3. Publish the checkpoint branch to a chosen writable remote without a PR.
   Confirm the remote head contains the checkpoint. If no writable remote
   exists or publication fails, report the limitation, keep the local
   checkpoint and do not call it available to another checkout.
4. Update **Glossary handoff** in the shaping issue (or parent): starting
   branch/base, owned paths, ordered checkpoint commits and their parents,
   head, remote URL and remote branch, publication state, and owner still
   undecided. Keep tentative meanings separate. In discovery, record the
   checkpoint beside the status line too. Do this after each phase, not only
   at final handoff. The issue is the durable recovery record; scratch files
   alone are insufficient.

On resume, read the issue's handoff before deciding whether this run has
vocabulary edits. Fetch its recorded branch and verify the exact checkpoint
and path-only commit range, then restore that branch and its definitions
before continuing. Verify the baseline from its recorded base; do not rely
on conversation history or another checkout's `.workspace/`. Never force a
checkout or automatically stash unrelated changes. If local edits obstruct
recovery, preserve them and report the obstruction.

After the final checkpoint, restore owned paths to the recorded starting
baseline before normal build. Usually switch safely to the starting branch;
verify tracked owned paths have no diff and newly introduced paths are
absent. On an existing change branch, the separately committed vocabulary
stays in its PR; record that destination rather than undoing its commits.
For an explicit restoration, first compare each path and index with the
owned checkpoint. Restore only verified owned edits, deleting a newly
created file only when it still matches the checkpoint. If later user edits
exist, stop restoration of that path and resolve ownership. Never discard
those edits, reset the whole tree, or change unrelated paths. Retain the
checkpoint branch until the destination safely contains its definitions.

## The phases

**Confirmation questions carry no recommendation**, whoever runs this
skill. The user decides each of them: each phase's confirmation, including
the parent issue's text at Ingest and [Resume mode](#resume-mode)'s
restatement; the Phase 5 story table; and the packet confirmation in
**Confirm, then write**, in [Shape one issue](#shape-one-issue). The two
product questions are confirmation questions too, as
[Pick the map](#pick-the-map) says.

**Checkpoint every phase.** Apply the glossary checkpoint procedure above
whenever the phase changed definitions. When the user confirms a phase,
write its result at once, and set the parent issue's status line to the next
phase: `personas`, `journey-map`, `moscow`, `stories`, then `finalize`.
Write every change to the parent issue's body, such as a checkpoint, its
status line or a point taken in, with
`lets backlog edit <parent> --body-file <file>`, and read the result as
[Read the result](#read-the-result) says. A
revision run that skips personas and the journey map goes from Ingest
straight to `moscow`.

Personas and the journey map go in the run's map. Everything else goes in
the parent issue.

The parent issue and the run's map are the resume point. A future session
with none of this conversation must be able to pick up exactly where this
one stopped.

### Phase 1: Ingest

Take in the input — a file path, an issue (`lets backlog item <i>`, for
its `title` field and its `body` field), pasted text, or just conversation.
When that read returns an `error` field, stop as
[Read the discovery parents](#read-the-discovery-parents) says for its
read. Then:

- Restate the scope in your own words; have the user confirm
- Pick the run's map, as [Pick the map](#pick-the-map) says, before the
  checkpoint writes anything
- Surface goals and non-goals
- List open questions as they emerge (they land in the parent issue)
- When the input is an issue, read its thread as [Issue
  comments](references/issue-comments.md) says, and show the user the list.
  Ask about each comment not labelled `read`, in list order, one at a time.
  Recommend taking it into the parent issue or dismissing it, with the
  reason. A point the user takes in goes into the parent's Scope or Open
  questions.

**Checkpoint:** The parent issue is public, so confirm its text first. Write
it from the parent template in
[templates/issue-template.md](templates/issue-template.md): the status line;
the `Input:` line, which names the input so a later run can match it: `#<i>`
for an issue, the path for a file, or the idea word for word for an idea in
words; the `Map:` line with the run's map; the confirmed scope; and any open
questions so far. A long conversation with no short statement of the idea
keeps `conversation, YYYY-MM-DD`, which no later run matches. First create
the run's map from
[templates/discovery-template.md](templates/discovery-template.md) when the
file is missing, so a later run that resumes the parent finds the map its
`Map:` line names. Then title the parent issue `Epic: <capability>`, and
create it with the discovery-parent mark:
`lets backlog create --title 'Epic: <capability>' --body-file <file> --kind Epic --discovery-parent`.
Phase 5 may turn it into a single story.

When `create` prints `result: found`, an issue already has that title, and
`create` did not mark it. Read it with `lets backlog item <key>`, using its
`key` field. It is this run's parent, made by an earlier try of this
Ingest, only when all three hold: its `state` field is `OPEN`, the
`Input:` line of its `body` field names this run's input, and its status
line says `next phase: personas`, the line Ingest writes. Then mark it with
one command, and go on with it:

- **Its body is the text the user just confirmed:**
  `lets backlog edit <key> --discovery-parent`.
- **Its body differs:** `create` kept the earlier try's body, so write the
  confirmed text and the mark together, with
  `lets backlog edit <key> --body-file <file> --discovery-parent`. The
  body is written before the mark, so the issue carries the mark only once
  its body is right, and no point the user took in is lost.

In every other case it is not this run's open parent: it is closed, its
`Input:` line names another input or it has none, or its status line is
missing or names another phase, as in an older discovery of the same input
that went past Ingest or finished. Name it to the user, and say that
`create` gave it the Kind Epic. Mark nothing, write nothing more to it, and
ask for another capability name for the title.

When the input is an empty epic, as
[Locate the discovery](#locate-the-discovery) found, the epic is the
parent. Write the parent template into the epic's own body, and give it
the mark in the same command, with
`lets backlog edit <epic> --body-file <file> --discovery-parent`, once the
user confirms the text. Create no issue, keep the title, and set no Kind: the epic has
one. The `Input:` line is `Input: #<epic>`, naming the epic itself. End the body with `## Original description`, holding the epic's old body word for word, so the input loses none of its text. When the old body was empty, leave the section out. **Scope** still restates the input in your
own words. Every later phase treats the epic as it treats any parent.

When the input is an issue, fetch its thread again, even when the first
fetch found nothing to ask about. Ask about each comment that is new or
edited since the last fetch. When a point goes into the parent, confirm the
updated body and write it with `lets backlog edit <parent> --body-file <file>`.
Repeat until a fetch finds nothing new. Then, when the run judged at least
one comment, post one reply on the input issue, as the reference says. It
lists each point taken in as `Taken into #<parent>:`, and each dismissal as
`Dismissed:`.

### Phase 2: Personas

Start from the personas already in the run's map. For the people this input
serves, reuse an existing persona first; extend its entry only if the input
reveals a lasting fact about them. Add a new persona only for a person the
map lacks; most runs add none. For each new persona:

- **Who** they are
- **Goal** they are trying to reach
- **Pain today** their real-world problem without a good tool
- **Success looks like** the lasting, observable signal they got value

When the run's product serves a persona whose entry is in another
product's map, move its entry to the root map's `## Shared personas`, under
its audience group. In the other map, leave a link to the root entry in its
place, as [templates/discovery-template.md](templates/discovery-template.md)
shows, and name the persona the same way in the run's map. That link is
the one edit a run makes to another product's map. A persona only one
product serves stays in that product's map.

Push back if personas are roles without needs ("admin") rather than people
with goals, or if an entry would stop being true once this run ships (see
[The map](#the-map)).

**Checkpoint:** write the Personas section of the run's map.

### Phase 3: Journey map

For each persona this run serves, find the journey they walk. Extend an
existing journey — add stages, re-annotate, link new stories — before
drawing a new one; draw a new journey only for a path the map lacks. Map the
persona's full path, not only this run's slice. Draw it:

```
  Discover ──► Sign up ──► First run ──► Daily use ──► Share
     │            │            │             │           │
    gap          gap        partial      supported      gap
```

Annotate every stage against the **real codebase** — read the code, do not
guess:

- `supported`: works today
- `partial`: exists but incomplete for this journey
- `gap`: does not exist

Cite the open issue that closes a gap as a full link,
`[#N](<issuesUrl>/N)`, where `<issuesUrl>` is the `issuesUrl` field that
`lets backlog where` printed; a bare `#N` does not link inside a repository
file. A `supported` stage carries no link.

**Checkpoint:** write the Journey Map section of the run's map, with
today's date on its freshness line.

### Phase 4: MoSCoW

Bucket the capabilities the journey surfaced into **Must / Should / Could /
Won't (this release)**.

- Every Must needs a reason tied to a persona's journey
- Push back on Must inflation: if everything is a Must, nothing is
- Won't is a decision, not a dumping ground — record why

**Checkpoint:** write the MoSCoW section of the parent issue.

### Phase 5: Stories

Cut the Must (then Should) work into stories:

- **Every story is a thin vertical slice:** end-to-end and demoable, never a
  horizontal layer. A persona can do something new when it ships.
- **Each story is one OpenSpec change.** Its future proposal's what and why
  fits in about 200 words. If the story packet already strains that budget,
  the story is too big: split it.
- **The first story is the walking skeleton:** the smallest working path
  through the whole journey.
- **Order by dependency first, then value.**
- **Size each story XS, S, M, L or XL.** L and XL are too big: split them.
- **Read the backlog before you cut**, as
  [Read the backlog list](#read-the-backlog-list) says: every page of
  `lets backlog list`, then every page of `lets backlog list --match <term>`
  with the new work's key terms, such as paths, command names and nouns
  from its scope, one `--match` for each. Read in full, with
  `lets backlog item <key>`, each issue it returns. Work that fits an open
  story, one whose `state` field is `OPEN` and whose `assignees` field is
  empty, updates that issue instead of duplicating it.

Each story gets a **story packet**: the story template in
[templates/issue-template.md](templates/issue-template.md). Every field is
required, because the `lets-go` run that plans the story starts with none of
this conversation. **Changed paths** is the one exception: write it whenever
you can name the paths the story creates, edits or deletes, and leave it out
otherwise. Give each path a code span of its own, and never name a path the
story only reads: `lets backlog waves` compares these paths to decide which
stories of the epic run at the same time.

**Size check-out:** after drafting the stories, review each against the
~200-word proposal budget. List every story that looks too large, each with
1-2 candidate split lines (or a one-line reason it genuinely resists
splitting), and resolve with the user before finalizing.

**One story or many:**

- **The whole run fits one story.** The parent issue becomes that story.
  Retitle it `<kebab-story-name> — <one-line outcome>` and replace its body
  with the story template, in one command:
  `lets backlog edit <parent> --title '<title>' --body-file <file> --kind Story --priority <priority> --size <size> --status Todo`.
  Create no issue. The parent keeps its discovery-parent mark. Keep the
  status line, input reference, `Map:` line and complete **Glossary
  handoff** recovery record when replacing the body. Keep an `## Original description` section too,
  as the last section of the body. Won't calls go in its Scope `out`.
- **More than one story.** The stories are sub-issues of the parent.

**Checkpoint:** Issues are public, so show the new and changed issues as a
table (title, blocked by, MoSCoW, size) and confirm. Put each blocker on the
story it blocks, never only on the parent, because `lets-go` cannot see a
blocker on a parent issue when it picks the next story. When something
blocks every story under the parent, give each story its own `--blocked-by`
link. Then create them in dependency order, blockers first, each with one
command:

```bash
lets backlog create --title '<title>' --body-file <file> --kind Story --priority <priority> --size <size> --status Todo --parent <parent> [--blocked-by <key>,<key>]
```

For each story:

1. `--priority` is the story's MoSCoW value: `Must`, `Should` or `Could`.
   `--size` is its size.
2. `--blocked-by` names the key of each issue that blocks it. A blocker
   this table creates comes first, so take its key from the `key` field
   its `create` printed. Pass no `--discovery-parent`: a story is no
   discovery parent.
3. Read the result as [Read the result](#read-the-result) says. On
   `result: failed`, stop, and create no later story.
4. To retry, run the same command again. It finds the issue it made, and
   finishes the writes left. Never search for the issue yourself, and never
   create it again another way.

When every story issue exists, set the status line to `next phase: finalize`.

### Phase 6: Finalize

First [finish the parent's setup](#finish-the-parents-setup). Take the
run's map from the parent's `Map:` line, as [Read the parent's
map](#read-the-parents-map) says. Remove the status line from the parent
issue. Keep the `Input:` and `Map:` lines, so the run always names what it
started from and where its map is. Resolve every open question, or move it
to the story it blocks. Link the journey stages in the run's map to the
stories that close them, each as `[#N](<issuesUrl>/N)`. `## Backlog` stays
a single link to the repository's issues page, `<issuesUrl>`, never a list
of issues. Show the user the stories
as a checklist of issue links.

Run [Glossary handoff](#glossary-handoff) before the ordinary handoff below.

Then hand off:

> The stories are GitHub issues under `#<parent>`. To start building, run `lets-go` on the default branch: it picks the next story, claims it and builds it. Run this skill again at any time to revise the plan.

## Shape one issue

Use this when the user brings one bug, chore or small story, or names an
open issue that has no packet. It shapes that one issue. It never edits a
discovery map. Work too large for one issue goes to
[Ask about discovery](#ask-about-discovery) instead. Another skill can send work
here too, such as `lets-brainstorm` when it splits a story; it gives you the
issue's parent and what blocks it.

1. **Find or create the issue.** When the user names no issue, search the
   open issues' titles first: `lets backlog find <words>`. If one in its
   `issues` field matches, ask whether it is the same work. If none does,
   you create it in step 7. When the input says open issues were already
   searched and none is the same work, skip the search, and create the
   issue in step 7. Read a named or confirmed issue with
   `lets backlog item <i>`. Read its thread as [Issue
   comments](references/issue-comments.md) says, and show the user the list.
   If the issue has a **Glossary handoff**, recover its recorded checkpoint
   before continuing or deciding whether this run has glossary edits. When
   its `kind` field, its `priority` field, its `size` field and its `status`
   field are all null, the issue is not on the backlog yet: put it there
   with `lets backlog add <i>`, and read the result as
   [Read the result](#read-the-result) says.
2. **Pick the Kind, and confirm it.** A Bug is something that should work
   and does not. A Chore is work no persona sees, such as a dependency bump,
   a CI fix or a tidy-up. A Story is something a persona can do once it
   ships.
3. **Read the code the issue names**, and search for more. Load shared,
   ancestor and affected-scope vocabulary and develop candidate meanings
   as above. Keep them tentative until step 6.
   **Relevant code** lists what you find, or `new` when the story builds on
   nothing that exists. **Changed paths** names, each in its own code span,
   the paths the story creates, edits or deletes, never a path it only
   reads; `lets backlog waves` compares these to decide which stories of an
   epic run at the same time. Leave it out when you cannot name them, such
   as for a bug whose **Relevant code** is `unknown`.
4. **Ask about each comment not labelled `read`**, in list order, one at a
   time, for every Kind. Recommend fold or dismiss, with the reason. When
   the packet already holds what a comment says, recommend dismiss, and say
   so.
5. **Interview for the Kind's template** in
   [templates/issue-template.md](templates/issue-template.md), one question
   at a time: the story template for a Story, the bug template for a Bug. A
   Chore has no template. It needs only its one-line outcome, and a title in
   the template's shape. When `openspec/discovery.md` exists, use its
   persona and journey names, but do not edit it. When it lists products,
   read the map of the issue's product and the root's `## Shared personas`
   instead, picking the product as [Pick the map](#pick-the-map) says, with
   one difference. Offer only the listed products, never a new one. When
   no listed product fits, use no map's names.
6. **Size it** XS, S, M, L or XL. L or XL is too big for one change:
   [ask about discovery](#ask-about-discovery), and write no glossary
   definition before the answer. Once sizing passes, agree each meaning and
   scope with the user and write it as
   [Develop the vocabulary](#develop-the-vocabulary) says.
7. **Confirm, then write.** The issue is public, so show the user its title,
   body, Kind, Priority and Size, and get a yes. This is a confirmation
   question, with no recommendation. The body carries every
   fold, so one write covers them all. When the user confirms that an
   existing packet stands unchanged, write nothing and leave its Project
   fields as they are. Otherwise write the packet, retaining any existing
   **Glossary handoff** recovery record when replacing the body. Write it
   with one command, as [Write an issue](#write-an-issue) says:
   - **An existing issue:** `lets backlog edit <i> --title '<title>' --body-file <file> --kind <kind> --priority <priority> --size <size> --status Todo`.
   - **A new issue:** `lets backlog create --title '<title>' --body-file <file> --kind <kind> --priority <priority> --size <size> --status Todo`,
     with `--parent <p>` and `--blocked-by <i>,<i>` when the issue has a
     parent or blockers, such as those `lets-brainstorm` gives.

   A Chore and a Bug get a Priority and a Size too. Read the result as
   [Read the result](#read-the-result) says, and go on with its `key`
   field.
8. **Fetch the thread again**, even when the first fetch found nothing to
   ask about. Show and ask about each comment that is new or edited since
   the last fetch. When a yes changes the body, confirm it and write it with
   `lets backlog edit <i> --body-file <file>`. Repeat until a fetch finds
   nothing new.
9. **Reply**, when this run judged at least one comment. Post one reply, as
   the reference says, with `lets backlog comment <i> --body-file <file>`.
   It lists every comment judged in steps 4 and 8. When the post fails,
   do as the reference says: report it, run nothing again, and stop.

Checkpoint any glossary edits and run [Glossary handoff](#glossary-handoff).
Then say that `lets-go` can take it: on the default branch, it picks the
next issue, or the user can name this one.

## Resume mode

When an open parent issue says `Discovery status: in-progress` (or the user
picked one of several):

1. **Read it and its map.** First
   [finish the parent's setup](#finish-the-parents-setup). Take the run's
   map from the parent's `Map:` line, as
   [Read the parent's map](#read-the-parents-map) says. Recover any
   recorded glossary checkpoint as above first. The status line records the next phase; the sections
   already present are confirmed work.
2. **Restate where discovery stopped** — a one-paragraph summary of what the
   parent issue and map already capture. When [the answers](#locate-the-discovery)
   confirmed phases of this parent, or confirmed this restatement, that
   work is settled: skip this confirmation, and go straight to the
   recorded next phase. Otherwise, confirm the restatement with the user,
   as a confirmation question with no recommendation.
3. **Continue from the recorded phase.** Do not re-litigate confirmed
   sections unless the user brings new information; then revisit and update
   them. When it says `finalize`, go straight to
   [Phase 6: Finalize](#phase-6-finalize).

### Finish the parent's setup

A parent whose Ingest stopped after the mark, such as on a failed Project
add, is found and resumed by a later run, which makes no `create` again. So
before Resume mode continues a parent, and before Finalize writes to one,
read it with `lets backlog item <parent>`.

- When its `kind` field is not `Epic`, which is also the case for an issue
  that is not on the backlog, run `lets backlog edit <parent> --kind Epic`
  before you go on. That edit puts the issue on the backlog too. Read the
  result as [Read the result](#read-the-result) says: on `result: failed`,
  stop, and tell the user the `write` field and the `message` field.
- The one exception is a parent that Phase 5 turned into one story: its
  `kind` field is `Story`, and its `title` field no longer starts with
  `Epic: `. Its Kind stays.
- When the read or the edit returns an `error` field, stop as
  [Read the discovery parents](#read-the-discovery-parents) says for its
  read.

## Revision mode

Use this when `openspec/discovery.md` exists and no run is in progress.
Before step 1, pick the run's map from what the user brings, as [Pick the
map](#pick-the-map) says, so you read no thread and change no stage first.

1. **Read the run's map**, then reconcile the map against reality. The
   stale-link check covers every map. The thread reads, the re-annotation
   and the freshness line below cover the run's map only.
   - Read the backlog list, as
     [Read the backlog list](#read-the-backlog-list) says, every page of
     it. Its pages show the shipped and open stories: a story is shipped
     when its `state` field is `CLOSED` and its `closedAs` field is
     `completed`, and dropped when its `closedAs` field is `not-planned`.
     Its `parent` field names the parent it sits under.
   - Find the links to closed issues in the root map,
     `<root.path>/openspec/discovery.md`, and in every product's map under
     `<root.path>/openspec/discovery/`. A link is stale when its target
     equals the `url` field of an issue whose `state` field is `CLOSED`, on
     any page of the list. Compare each link target in those files with
     those `url` fields, with no other filter.
     When none is stale, go on. Re-check each stale link's stage against the
     code, in the map that links it, and change nothing else in another
     product's map. Set its status by the [Journey map](#phase-3-journey-map)
     definitions; open issues do not decide it. Then do one of:
     - the stage now works: upgrade it and drop the link;
     - an open issue now closes the gap: link that one instead;
     - nothing open does: drop the link and keep that status.
   - **Read the thread of each open issue the map links**, one issue at a
     time, in the order the backlog list gives them. Keep each link whose
     target equals the `url` field of an issue whose `state` field is
     `OPEN`, and use that issue's `key` field. Finish each issue before you
     fetch the next:
     1. Fetch the thread and show the list, as [Issue
        comments](references/issue-comments.md) says.
     2. Ask about each comment not labelled `read`, in list order, one at a
        time. When a comment changes the packet, recommend a fold, naming
        the line. When it changes a stage and not the packet, recommend
        updating the map, naming the stage. When the packet already holds
        it, or it changes neither, recommend dismiss, and say why.
     3. Write what the answers call for. For a fold, show the folded body,
        get a yes, and write it once with
        `lets backlog edit <i> --body-file <file>`. Write the body only. The
        story may be In Progress, so pass no other option: its title and
        Project fields stay as they are. For a map change, edit
        the run's map now, with one of the three outcomes above.
     4. If you asked anything, fetch the thread again after the write, or
        after the last answer when nothing was folded. Ask about each new or
        edited comment, and write what each yes calls for. Repeat until a
        fetch finds nothing new.
     5. Post one reply with `lets backlog comment <i> --body-file <file>`,
        as the reference says, failure included. An issue with nothing to
        ask gets no second fetch and no reply.
   - Re-annotate every journey stage against the code; stages move to
     `supported` as their stories ship
   - Update the freshness line to today
2. **Take in what the user brings** — a new PRD, new requirements, changed
   priorities, learnings from shipped stories. New work is a new run with
   its own parent issue: Ingest, then MoSCoW and Stories. Revisit Personas
   and the Journey Map only when the input changes who the product serves or
   how they use it.
3. **Priorities of existing stories are revisable too:** update the story's
   MoSCoW line, with its reason, and set its Priority in the same step, with
   one command: `lets backlog edit <i> --priority <priority> --body-file <file>`.
   Pass no `--status` and no other field option: the story may be In
   Progress.
4. **Never silently delete a story.** When the user agrees that a story is
   superseded, close it as not planned with a one-line reason, so the
   plan's history stays legible:
   `lets backlog supersede <i> --by <m> --reason <reason>`, where `<m>` is
   the story that supersedes it. The backlog records the reason
   `Superseded by <label of m>: <reason>`. Quote a reason that holds a
   space.
   - **`result: closed`:** the story is closed, or was closed already.
   - **`result: failed`:** stop. Tell the user which write failed, from its
     `write` field, and the backend's error, from its `message` field. To
     retry, run the same command again: it writes nothing when the first
     close landed.
   - **An `error` field:** nothing was written. Show its `message` field,
     and stop.

## Glossary handoff

Work through these steps in order. "You" is the agent; "the user" is the
person shaping with you.

### Decide whether to ask

1. Compare this run's owned glossary paths and checkpoints with the
   starting baseline. Include checkpoints you recovered on resume. Ignore
   unrelated changes.
2. If this run made no glossary edits, use the ordinary handoff. Ask no
   glossary question, and skip the rest of this section.

### Ask who carries the edits

1. Ask the user which pull request carries the edits. Recommend the pull
   request of the first story in dependency order. For one story, that is
   its own pull request. Do not ask again whether the meanings are
   accepted.
   - For one story, offer its build branch and pull request, or a
     documentation pull request if the user stops after shaping. Create
     that pull request only if the user chooses it.
   - For definitions several stories share, offer one story's pull
     request, or a documentation pull request that lands first.
2. Pick exactly one owner. Never copy the edits into other pull requests,
   and never stack independent work automatically.
3. If you are shaping on a change branch and split off another story, the
   definitions stay in the original change's glossary commit, unless the
   user picks a safe alternative. When the split story needs them, record
   the original issue and pull request as the owner. Still [ask who carries
   the edits](#ask-who-carries-the-edits).

### Record the choice

1. In the owner issue, or the shaping parent, extend **Glossary handoff**
   with: the owner issue and pull request, the affected paths, the base,
   the remote URL and branch, the full ordered checkpoint range, and
   whether it is published.
2. In each affected packet, point **Depends on** at that record. Never
   copy definitions into issue bodies.
3. If the user stops before choosing an owner, record that the choice is
   pending. The work stays an unresolved prerequisite.

### Set up a documentation pull request

Only when the user chose a documentation pull request:

1. Confirm the issue and the pull request content with the user.
2. Create a Chore issue with a one-line documentation outcome, in one
   command:
   `lets backlog create --title '<title>' --body-file <file> --kind Chore --priority <priority> --size <size> --assign-self --status 'In Progress'`.
   It assigns you before it sets In Progress, so the Chore is never Todo
   for another build to pick.
3. When it prints `result: failed`, tell the user the setup is incomplete,
   and do not call it ready. Finish it by running the same command again,
   which finds the issue it made. Never create a second one.
4. Use the verified glossary-only holding branch, or move its owned
   commits to a clean documentation branch. Open the pull request with
   `Closes #<chore>`. It never closes the implementation story or an
   unfinished parent.
5. This pull request creates no OpenSpec change. It still uses separate
   `docs:` commits, runs the project's checks before you push, follows
   the finishing rules that apply, and leaves the merge to the user.
   Never commit to the default branch. A change branch that holds code
   cannot become this pull request; take only the verified glossary
   commits.

### Link the blocked stories

1. Ask the user before you add blockers. Then, on each other story that
   needs the unmerged definitions, run
   `lets backlog edit <dependent> --blocked-by <owner>`, where `<owner>` is
   the owner issue number recorded in **Glossary handoff**, not the Project
   owner login or the PR number. Never put the blocker only on the parent,
   and never use a "relates to" link.
2. If the user declines the links, make the dependent story's
   **Depends on** name the owner, the definitions it needs and the
   unresolved prerequisite. Do not call the story ready. Build's
   glossary check must still stop it.
3. Independent stories can use the definitions once the owner's pull
   request merges.

### Hand over

1. Restore the owned paths to the baseline, as
   [Preserve glossary edits between
   sessions](#preserve-glossary-edits-between-sessions)
   says, before normal build. Keep the holding branch until the
   destination holds its edits. After the transfer, record the
   destination branch, commits and pull request in the issue's
   **Glossary handoff**.
2. If a checkpoint is unpublished or missing, resolve that first. It
   never permits writing competing definitions in another checkout.

## Handing off to lets-go

- Discovery **never** creates changes. `lets-go` creates them, one story at
  a time.
- `lets-shape` creates no change and no change branch. The issues it files
  and a glossary holding branch are its own. It ends on the branch it
  started on, with no edits of its own left in the working tree, except the
  discovery maps, `openspec/discovery.md` and the files under
  `openspec/discovery/`, when discovery ran.
- `lets-go` picks the next story, and owns the selection rule. The user can
  also name an issue for it.
- The story packet is the input — it must stand alone.
- One story per change. If the user asks you to batch-create proposals for
  all stories, decline and explain: proposals written ahead of
  implementation go stale and overlap on shared specs.

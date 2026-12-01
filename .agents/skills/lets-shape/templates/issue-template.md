# Issue templates

One shape for each Kind. Every field is required unless marked optional.
Read [Plain language](../references/plain-language.md) before filling one.
The next person or agent needs to understand the outcome, scope and next
work from the issue body alone. Explain necessary terms and keep the field
names below unchanged.

## Parent issue (one per discovery run)

Title: `Epic: <capability>`

```markdown
> Discovery status: in-progress — next phase: <personas | journey-map | moscow | stories | finalize>
> Input: <#<i> for an issue, the file path, the idea word for word, or "conversation, YYYY-MM-DD">
> Map: <path>

## Scope

<the confirmed scope, restated in your own words>

## MoSCoW

### Must
- <capability> — <why, tied to a persona's journey>

### Should
- <capability> — <why>

### Could
- <capability> — <why>

### Won't (this release)
- <capability> — <why it's deferred>

## Shared decisions

- <a decision every story in this run relies on> (optional)

## Open questions

- <question, until resolved> (only while the run is in progress)

## Original description

<the epic's body from before Ingest, word for word> (optional)
```

`## Original description` appears only when the parent is an empty epic
that discovery shaped in place, and its old body was not empty. It stays
the last section of the body for good. Such a parent keeps the epic's own
title instead of `Epic: <capability>`.

`Map:` names the run's discovery map, from the repository root, such as
`openspec/discovery.md` or `openspec/discovery/<product>.md`.

When the run finalizes, remove the status line (keep the `Input:` and `Map:` lines) and the Open
questions section, which must be empty by then.
GitHub lists the sub-issues itself; don't repeat them in the body.

## Story issue

Title: `<kebab-story-name> — <one-line outcome>`

```markdown
<one-line outcome>

- **Persona served**: <persona>
- **Journey segment**: <stage(s) covered>
- **MoSCoW**: <Must | Should | Could> — <why>
- **Why this story / why now**: <rationale; the first story is the walking skeleton>
- **Depends on**: <#N, #N — or "nothing">
- **Scope**: in: <2-5 items> / out: <1-2 items>
- **Relevant code**: <paths / modules found during exploration, including files the story only reads, or "new">
- **Changed paths**: <`path`, `path` — each path the story creates, edits or deletes, in a code span of its own, never a path it only reads; leave the line out when you cannot name them> (optional)
```

When the run fits one story, the parent issue takes this shape instead, keeping the
status line, input reference and `Map:` line above the outcome. The status line
stays until the run finalizes; the `Input:` and `Map:` lines stay for good. So does
an `## Original description` section, at the end of the body.

## Bug issue

Title: `<kebab-bug-name> — <one-line outcome>`

```markdown
<one-line outcome: what works once this is fixed>

- **Expected**: <what should happen>
- **Actual**: <what happens, with the error text if there is one>
- **How to reproduce**: <steps, or the command>
- **Relevant code**: <paths / modules, including files the fix only reads, or "unknown">
- **Changed paths**: <`path`, `path` — each path the fix creates, edits or deletes, in a code span of its own, never a path it only reads; leave the line out when you cannot name them> (optional)
- **Scope**: in: <1-3 items> / out: <1-2 items>
```

## Chore issue

Title: `<kebab-chore-name> — <one-line outcome>`. A chore has no template: its body is the one-line outcome.

## Glossary recovery record (optional for every Kind)

Append this section to a parent, story, bug or chore only when shaping has
owned glossary edits or the packet references their owner. Preserve an
existing record verbatim when rebuilding any issue body, including when a
parent becomes a story. Update its confirmed facts without dropping the
checkpoint history. Omit the section when there is no glossary handoff.
A dependent packet can link to the complete owner record in **Depends on**
instead of repeating it, but must retain any unresolved prerequisite.

```markdown
## Glossary handoff

- **Owner**: <issue and PR, or explicitly undecided>
- **Owned paths**: <exact project glossary paths>
- **Starting branch and base**: <branch and full commit>
- **Remote and branch**: <remote URL and checkpoint branch, or local-only>
- **Checkpoints**: <ordered full commit IDs and their parents; recorded head>
- **Publication**: <verified remote head, or unavailable with reason>
- **Prerequisites**: <dependent stories, confirmed blocker links or declined links with unresolved requirement>
- **Destination**: <branch, imported commits and PR when available; otherwise pending>
```

Do not copy definitions into this record. Recover their committed contents
from the checkpoint before resuming work.

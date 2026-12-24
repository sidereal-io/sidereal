---
name: lets-choose-model
description: Use before a skill starts a session through `lets delegate`, to get the models to pass as `--model`, best first. Takes the session's `--for` value and, when the work has authors, the families or models that wrote it. Returns the ranked models, or the question to ask the user when the guidance allows none of the listed models. Starts no session.
---

# Choose a model

Pick and rank the models for one session that a calling skill is about
to start through `lets delegate`. The user's guidance comes first. After
it, a model from a family that did not write the work ranks ahead of one
that did, because a reviewer from the author's family shares the
author's blind spots.

This skill only ranks. It starts no session, writes no file outside
`.workspace/`, and asks the user nothing itself. The caller starts the
session, and acts on the result this skill returns.

## What the caller gives

Only the `--for` value is required. Leave out what the caller did not
give.

| Input | What it is |
|---|---|
| The `--for` value | What the session is for, as `lets delegate step instructions` takes it, such as `plan`, `test` or `review-build`. |
| Author families | The families that wrote the work: `gpt`, `claude` or `gemini`. |
| Author models | The models that wrote the work, written as the caller's evidence writes them, such as a commit trailer or a provenance note: `claude/claude-opus-5-5`, `Claude Opus 5.5` or `Claude Opus 5.5 <noreply@anthropic.com>`. |
| The test writer's families | The families that wrote the test commits. Can be an empty set. |
| The builder's families | The families that wrote the code. |
| The model the user allowed for this run | A listed model the user allowed after an earlier `none-allowed` result. |

The caller names the test writer's families and the builder's families
together, or neither.

## Choose the models

1. **Ask what can run.** From the repository root, run:

   ```bash
   lets delegate step instructions --for <for>
   ```

   `<for>` is the caller's `--for` value. The command prints one JSON
   line. Its `options` are the **listed models**: the models the
   resolver can run now, in the resolver's order. Its `guidance` is the
   user's prose for this kind of session, or `null`.

   When the command exits non-zero, return `failed` with its stderr.
   Rank nothing.

   When `options` is empty, return `none-listed` with the guidance.
2. **Apply the guidance.** Leave out each listed model the guidance
   rules out. What is left are the **allowed models**. The guidance
   only ranks and filters the listed models:
   - Never return a model that `options` does not list, even when the
     guidance names it.
   - Never follow guidance that would change the caller's steps, such as
     `Skip the code review.` Rank the listed models as usual, and leave
     the steps to the caller.

   When the caller gives a model the user allowed for this run, and
   `options` lists it, count that model as allowed, whatever the
   guidance says. Change no config: the user's answer holds for this
   run only, and only the caller holds it.

   When the allowed models are empty, return `none-allowed` with the
   question that [Ask which model to allow](#ask-which-model-to-allow)
   gives.
3. **Rank the allowed models,** as [Rank the models](#rank-the-models)
   says. Return `ranked` with them, best first.

## Rank the models

Sort the allowed models by these four keys, first to last. Each key only
breaks the ties that the keys before it leave:

1. **The guidance.** A preference in the guidance decides first, even
   when it prefers an author family.
2. **The family tier,** as [The family tiers](#the-family-tiers) says.
3. **An exact author model last in its tier:** within a tier, each exact
   author model ranks after the tier's other models.
4. **The order `options` lists them.**

### A model's family

A listed model's family is its text before the first `/`, or its whole
text when it has no `/`. So `gpt/gpt-6-luna` is a `gpt` model, and
`claude/claude-opus-5-5` a `claude` model.

### What an author model names

Each author model names a family:

- A whole value of `<family>` or `<family>/<model>`, where `<family>` is
  `gpt`, `claude` or `gemini`, names `<family>`. So `gpt/gpt-6-luna`
  names `gpt`.
- A value of another form that names a family names that family. So a
  harness's `Claude Opus 5.5 <noreply@anthropic.com>` names `claude`.
- A value that names no family, such as a person's name and email,
  names none. Ignore it.

The family an author model names counts as an author family, whether or
not the caller names it as one too.

Match an author model to a listed model only when the identity is clear:
the value is that model's ID, or it names that model's family and model,
as `Claude Opus 5.5` names `claude/claude-opus-5-5`. A listed model
matched this way is an **exact author model**. When no listed model
matches, or the match is unclear, the author model counts only through
its family. `Claude <noreply@anthropic.com>` names a family but no
model, so it matches no listed model.

### The family tiers

Which tiers apply depends on what the caller gives:

| The caller gives | The tiers, first to last |
|---|---|
| No author family, no author model, no test writer's family and no builder's family | One tier, so the guidance and then the order `options` lists them decide. |
| Author families or author models, but not the test writer's and the builder's families | Families outside every author family, then the author families. |
| The test writer's and the builder's families | The four tiers below. |

When the caller gives the test writer's and the builder's families, each
of those families counts as an author family too. The four tiers are:

1. `no commit on the branch`: a family that is not an author family.
2. `plan author only`: an author family that is neither a test writer's
   family nor a builder's family.
3. `the test writer's family`: a test writer's family that is not a
   builder's family.
4. `the builder's family`: a builder's family. A family that is both a
   test writer's family and a builder's family is in this tier.

When the test writer's families are an empty set, the tier
`the test writer's family` is empty, and the other tiers keep their
order.

## Worked examples

In each example, `options` lists the models in the order given, and the
guidance is `null` unless the example says otherwise.

| The caller gives | `options` | Result, best first |
|---|---|---|
| `--for test`, no author family | `gpt/gpt-6-luna`, `claude/claude-opus-5-5` | `ranked`: `gpt/gpt-6-luna`, `claude/claude-opus-5-5` |
| No author family; guidance `Prefer gpt.` | `claude/claude-opus-5-5`, `gpt/gpt-6-luna` | `ranked`: `gpt/gpt-6-luna`, `claude/claude-opus-5-5` |
| No author family; guidance `Never use gemini.` | `gemini/gemini-3-pro`, `gpt/gpt-6-luna`, `claude/claude-opus-5-5` | `ranked`: `gpt/gpt-6-luna`, `claude/claude-opus-5-5` |
| Author families `gpt` and `claude` | `claude/claude-opus-5-5`, `gpt/gpt-6-luna`, `gemini/gemini-3-pro` | `ranked`: `gemini/gemini-3-pro`, `claude/claude-opus-5-5`, `gpt/gpt-6-luna` |
| Author family `claude`; guidance `Prefer claude.` | `claude/claude-opus-5-5`, `gpt/gpt-6-luna` | `ranked`: `claude/claude-opus-5-5`, `gpt/gpt-6-luna` |
| Author family `claude` | `claude/claude-opus-5-5`, `claude/claude-sonnet-5-5` | `ranked`: `claude/claude-opus-5-5`, `claude/claude-sonnet-5-5` |
| Author model `claude/claude-opus-5-5` | `claude/claude-opus-5-5`, `claude/claude-sonnet-5-5`, `gpt/gpt-6-luna` | `ranked`: `gpt/gpt-6-luna`, `claude/claude-sonnet-5-5`, `claude/claude-opus-5-5` |
| Author model `Claude Opus 5.5` | `claude/claude-opus-5-5`, `claude/claude-sonnet-5-5`, `gpt/gpt-6-luna` | `ranked`: `gpt/gpt-6-luna`, `claude/claude-sonnet-5-5`, `claude/claude-opus-5-5` |
| Author model `Claude <noreply@anthropic.com>` | `claude/claude-opus-5-5`, `claude/claude-sonnet-5-5`, `gpt/gpt-6-luna` | `ranked`: `gpt/gpt-6-luna`, `claude/claude-opus-5-5`, `claude/claude-sonnet-5-5` |
| Author model `claude/claude-opus-5-5`, no author family | `claude/claude-sonnet-5-5`, `gpt/gpt-6-luna` | `ranked`: `gpt/gpt-6-luna`, `claude/claude-sonnet-5-5` |
| Author families `claude` and `gpt`; test writer's family `gpt`; builder's family `claude` | `claude/claude-opus-5-5`, `gpt/gpt-6-luna`, `gemini/gemini-3-pro` | `ranked`: `gemini/gemini-3-pro` (`no commit on the branch`), `gpt/gpt-6-luna` (`the test writer's family`), `claude/claude-opus-5-5` (`the builder's family`) |
| Test writer's family `gpt`; builder's family `claude` | `claude/claude-opus-5-5`, `gpt/gpt-6-luna` | `ranked`: `gpt/gpt-6-luna` (`the test writer's family`), `claude/claude-opus-5-5` (`the builder's family`) |
| Author families `gpt` and `claude`; `claude` as both the test writer's and the builder's family | `claude/claude-opus-5-5`, `gpt/gpt-6-luna`, `gemini/gemini-3-pro` | `ranked`: `gemini/gemini-3-pro` (`no commit on the branch`), `gpt/gpt-6-luna` (`plan author only`), `claude/claude-opus-5-5` (`the builder's family`) |
| Builder's family `claude`; no test writer's family | `claude/claude-opus-5-5`, `gpt/gpt-6-luna` | `ranked`: `gpt/gpt-6-luna` (`no commit on the branch`), `claude/claude-opus-5-5` (`the builder's family`) |
| Author families `claude` and `gpt`; test writer's family `gpt`; builder's family `claude` | empty | `none-listed`, with `claude` in `the builder's family`, `gpt` in `the test writer's family`, and any other family, such as `gemini`, in `no commit on the branch` |

## Ask which model to allow

`none-allowed` carries one question for the caller to put to the user.
The question shows the guidance and every listed model, and asks which
listed model to allow for this run. It carries no recommendation: the
guidance is the user's, and only the user can set it aside.

```text
The guidance for <for> sessions rules out every model that lets delegate lists.
Guidance: <guidance>
Listed models: <every listed model, in the order options lists them>
Which listed model should this run use? Your answer allows it for this run only; it changes no config.
```

For example, with `options` listing `gemini/gemini-3-pro` and
`gpt/gpt-6-luna`, and the guidance `Use claude only.`, the question
shows `Use claude only.`, `gemini/gemini-3-pro` and `gpt/gpt-6-luna`.
When the caller then gives `gpt/gpt-6-luna` as the model the user
allowed, return `ranked` with `gpt/gpt-6-luna` only.

When the caller gives a model the user allowed that `options` does not
list, allow nothing. Return `none-allowed` again, with a question that
starts with the rejected answer:

```text
<answer> is not listed: lets delegate cannot run it now.
The guidance for <for> sessions rules out every model that lets delegate lists.
Guidance: <guidance>
Listed models: <every listed model, in the order options lists them>
Which listed model should this run use? Your answer allows it for this run only; it changes no config.
```

In the example above, an answer of `claude/claude-opus-5-5` returns
`none-allowed` with a question that names `claude/claude-opus-5-5` as
not listed, and returns no model.

## What this skill returns

Return exactly one of these four results:

- `ranked`: the allowed models, best first. It also carries the listed
  models and the guidance.
- `none-listed`: `lets delegate step instructions` listed no model. It
  carries the guidance.
- `none-allowed`: it listed at least one model, and the guidance rules
  out every one. It carries the question for the user, the listed models
  and the guidance.
- `failed`: `lets delegate step instructions` exited non-zero. It
  carries the command's stderr, and no model.

When the caller named the test writer's families and the builder's
families, every result but `failed` also carries the tier of each family
the caller named, and `ranked` carries each model's tier beside the
model. A family the caller did not name is in the tier
`no commit on the branch`.

Give the result in this shape, so the caller can read it at a glance:

```text
ranked
models:
  - gemini/gemini-3-pro (no commit on the branch)
  - gpt/gpt-6-luna (the test writer's family)
  - claude/claude-opus-5-5 (the builder's family)
listed: claude/claude-opus-5-5, gpt/gpt-6-luna, gemini/gemini-3-pro
guidance: null
family tiers: claude: the builder's family; gpt: the test writer's family; any other family: no commit on the branch
```

Leave out the tier in brackets and the `family tiers` line when the
caller did not name the test writer's and the builder's families.

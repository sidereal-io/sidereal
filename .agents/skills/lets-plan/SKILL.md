---
name: lets-plan
description: Plan one claimed change in an OpenSpec project, on the change's branch. Runs openspec-propose for the change, or continues it, and stops when the plan is ready. Use when lets-go runs the plan step, or when someone asks to plan or carry on planning the change on the current branch.
---

# Let's plan

Plan one change, on its branch. This is the plan step. `lets-go` claims
the issue and routes it first. Run every command below from the repo
root.

In planning status, say which change is ready or what decision or artifact
is still needed.

## Find where you are

1. Find the default branch:
   `gh repo view --json defaultBranchRef --jq .defaultBranchRef.name`.
2. Run `git branch --show-current`. On the default branch, say that
   `lets-go` starts an issue, and stop. Otherwise the branch is the
   change's name, `<name>`.
3. The current branch is `<branch>` and the change name is `<name>`.
   Take the issue's key, `<i>`, from the first of these that gives one:
   the `Key:` line of the step prompt; a key the caller gives; or a
   search with `lets backlog find <branch>`, as below. The key is the
   one `lets backlog` prints, such as `149` on GitHub. Take the route
   line from the caller: it names the selected schema and explains the
   choice. To search for the issue:

   ```bash
   lets backlog find <branch>
   ```

   Of the issues in its `issues` field, keep the one whose title starts
   with `<branch> — `. Its `key` field is `<i>`. If none or several
   match, say that `lets-plan` needs the issue number, and stop. When it
   prints an `error` field, show the user its `message` field, and
   stop. For `error: no-backlog`, say to run the `lets-setup-backlog`
   skill.
4. Read the item's work item reference, the line the draft pull request
   names it by, and the issue's Kind. Run `lets backlog item <i>` and
   keep its `reference` field for the draft pull request: the brainstorm
   puts it, unchanged, in the pull request's description. Keep the
   `kind` field too, the issue's Kind, such as `Bug`: the brainstorm
   records it in the change's `.openspec.yaml`, where later steps read
   whether the change is a bug. Without the `kind` field, a bug gets no
   reproduction before its fix. When it prints an `error` field, show
   the user its `message` field and stop here, before `## Plan`, so
   nothing is written yet and a rerun starts clean.

## Plan

If `openspec/changes/<name>/` does not exist and you have no route line,
stop: say that `lets-go` routes and claims the issue. Otherwise invoke
`openspec-propose` for `<name>`, issue `#<i>`:

- Existing change: continue it. Keep the schema in its `.openspec.yaml`,
  even when the route names another.
- New change: give it the route line for the proposal's commit
  message. When the route is `lets-minimal` and the flow's schema is
  not, say to use the schema `lets-minimal`. The flow's schema is the
  `schema:` line of `openspec/config.yaml`.

## When propose stops

Read the state:

```bash
openspec instructions apply --change <name> --json
```

- `ready`: say the plan is ready. On `lets-standard`, the plan review
  comes next.
- Anything else: say that propose stopped early, for example to ask a
  question, and stop.

## Rules

- Never plan on the default branch.
- Never build, and offer no handoff.
- Write no artifact yourself. The skills you invoke write them.
- When the prompt has an `## Author` section, put its `Co-Authored-By`
  line in the trailer block of every commit this step makes: the
  message's last paragraph, after a blank line, with any other
  trailers. Git reads trailers only from that paragraph, and review
  plan reads this one to find the plan's model family.

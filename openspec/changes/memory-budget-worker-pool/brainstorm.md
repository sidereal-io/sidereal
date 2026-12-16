## Story

#591 memory-budget-worker-pool — a large TIFF and many small JPEGs process side by side, with workers limited by memory, not only by count.
https://github.com/sidereal-io/sidereal/issues/591

## Decisions

The thread holds only the lets-go claim comment, so no comment shaped a decision. The packet leaves no question to the user. Rows D1–D8 were recommendations that the lets-go run accepted at its `auto` question mode; the user has not yet decided them.

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | Does the worker from #527 already run goals side by side? | No. One worker claims one goal with `claim_next` (`FOR UPDATE SKIP LOCKED`), carries it out, then claims the next. SKIP LOCKED already lets several workers claim goals without a table change. | Evidence: `server/crates/server/src/processing.rs`, ADR-022 |
| D2 | Would a pool alone let previews run side by side? | No. `WorkerRunner` holds a one-slot semaphore, so previews run one at a time across every caller. The pool must replace that slot as the limit on previews. | Evidence: `server/crates/server/src/preview.rs` |
| D3 | What drives a run's peak memory? | The decoded pixel size, not the file's byte size: a JPEG preview holds at most 4 × decoded + 2 MiB, a PNG preview at most decoded + 2 MiB, and a header read under 1 MiB. | Evidence: memory tests in `server/crates/packs/image` |
| D4 | Is a run's expected peak one fixed number per Operator, or does it depend on the input? | It depends on the input. The Operator declares the expected peak of each run from what it can learn about the version before the run. design.md decides how. | Assumption |
| D5 | When the oldest waiting run does not fit in the memory left, may smaller runs queued after it start first? | No. Runs start in the order they asked for memory, so no run waits forever. A run larger than the whole memory budget waits until nothing else runs, then runs on its own. | Assumption |
| D6 | While a goal waits for memory before its first run, does Nova see it Pending or Running? | Pending. The pool claims a goal only when its first run can start. A goal that waits for memory between its own runs stays Running. | Assumption |
| D7 | Can Sam set the number of workers? | No. The server fixes it from the number of CPUs it may use. The memory budget is the only new setting. | Assumption |
| D8 | What is the memory budget setting called, and in what unit? | `memory_budget_mib` in a new `[processing]` section: a whole number of at least 1, overridden by `SIDEREAL_PROCESSING_MEMORY_BUDGET_MIB` and listed in `docs/install.md`. | Assumption |
| D9 | What is the memory budget when Sam sets nothing? | 1024 MiB: two previews at the 512 MiB preview ceiling, or one large TIFF beside many small JPEGs. Sam raises it on a larger machine. | Assumption |
| D10 | Does the pool enforce each run's expected peak? | No. It uses the expected peak only to decide when a run may start. The preview helper keeps enforcing its own 512 MiB preview ceiling (ADR-020). | Assumption |
| D11 | Which terms go in the glossary? | Tentative until the user confirms. Worker pool: the workers in one server that carry out processing goals side by side. Memory budget: the most memory that the runs of the worker pool may expect to hold at once, which Sam sets. Expected peak: the most memory one Operator run declares it may hold. Preview ceiling: the helper's 512 MiB limit; code may keep the `BUDGET` constant name. | Assumption |

## Changes from the story

- Added: the 512 MiB limit of the preview helper is called the preview ceiling in documents, so that "budget" has one meaning (D11).
- Added: the number of workers is fixed by the server from its CPUs, not a setting (D7). The story named only the memory budget as a setting.

Confirmed by user: no

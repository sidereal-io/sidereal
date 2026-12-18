**Why:** Core checks a version's stored object only before an Operator runs, so an Operator that changes those bytes during its run still gets values stored from them; #529 found this gap, and `docs/plugins.md` promises that inputs are not changed behind core's back.

## Story

#549 input-changed-during-run-refused — a run whose Operator changes its stored input is recorded failed and stores nothing.
https://github.com/sidereal-io/sidereal/issues/549

## Decisions

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | What counts as the stored input having changed during the run? | After the run, core opens the object again by its path and compares its size and its BLAKE3 hash with the version's recorded size and hash. A write that keeps the size, and a file swapped in at the same path, both count. Each run adds one read of at most 100 MiB. | Assumption |
| D2 | Which runs get the check after the run? | Every run in which the Operator returned: it succeeded, failed or was cancelled. A changed input replaces the Operator's own failure reason. | Assumption |
| D3 | What reason does a run over a changed input record? | `the stored object no longer matches its version`. It is true whatever changed the bytes, and whenever. | Assumption |
| D4 | Where does the check run? | In `execute`'s blocking task, right after `execute_operator` returns and before `check`, `publish` and `store`. So a run over a changed input publishes no preview and stores no value. | Evidence: `server/crates/core/src/operations.rs` (`execute`, `run_operator`) |
| D5 | Does a changed input also replace a reason core found during the run, such as `the preview could not be stored`? | Yes, for the same reason as D2: damaged stored bytes matter more to Pat than why the run failed. | Assumption |
| D6 | Does the check run after an Operator panics? | No. A panic ends `execute`'s blocking task, so the Operator did not return (D2). The run keeps the reason `the operator stopped`, and stores nothing, as today. | Evidence: `server/crates/core/src/operations.rs` (`execute`); `server/crates/plugin-abi/src/lib.rs` (`ExecutionError` has no panic case) |
| D7 | Which spec changes? | `asset-facets`: the requirement "The Operator reads only the bytes its version recorded" gains the check after the run, with scenarios for a same-size write, a longer object, a failed Operator whose reason is replaced, and an unchanged object that still succeeds. | Evidence: `openspec/specs/asset-facets/spec.md` |
| D8 | How do tests change the input during a run? | A test Operator writes to the object's file through the path the test fixture gives (`Fixture::object`), as the size test before the run already does. | Evidence: `server/crates/core/src/operations/fails.rs`, `server/crates/core/src/operations/fixture.rs` |
| D9 | Does the check before the run switch to the same reason? | Yes. Both checks record `the stored object no longer matches its version`, so Pat sees one reason for one problem. It is true before the run too, because the object matched its version when it was stored. The size test in `operations/fails.rs` changes its expected reason. | Assumption |
| D10 | What does core record when it cannot open the stored object again after the run, for example because it was deleted? | The run fails with the reason core already uses before the run, `the stored object could not be opened: <error>`, and stores nothing. A passing read error is not a changed object. | Assumption |

## Changes from the story

- **Added:** the check after the run also covers runs that fail or are cancelled, not only runs that would store values (D2, D5).
- **Changed:** the story asks for a reason that says the input changed. The reason instead says the stored object no longer matches its version, because the check cannot tell when the bytes changed (D3, D9).

Confirmed by user: yes

**Why:** The events-socket tests in `web/src/Access.test.tsx` fail when the machine is busy, so `mise run check` and CI's `web` job report failures that are not faults, and they already block unrelated branches.

## Story

#550 events-socket-tests-flaky-under-load — the events-socket tests in Access.test.tsx pass whatever the machine's load: https://github.com/sidereal-io/sidereal/issues/550

## Decisions

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | Does the failure reproduce, and with what message? | Yes. With 24 busy loops on 8 cores, every run failed 1 to 8 of the 10 tests the filter matches. Those are the 9 tests of the "the events socket" block, and "sends no more files once the events socket ends the session" in the "a pick while the session ends" block, which this change leaves as it is. The failures were `expected [] to have a length of 1 but got +0` (no socket yet) and `expected false to be true` (socket not yet closed). Unloaded, 3 of 3 runs passed. | Evidence: runs of `vitest run src/Access.test.tsx -t "events socket"` in this brainstorm |
| D2 | Why do the tests depend on timing? | `findByRole` resolves as soon as the button is in the DOM. React opens or closes the socket later, in the `useEffect` that calls `watchSession` (`web/src/Access.tsx`). Under load the test checks the socket before that effect has run. | Evidence: `web/src/Access.tsx` and the failing assertions in D1 |
| D3 | Which tests does the fix cover? | Every test in the "the events socket" block, not only the 2 the issue names. The block has 9 tests. Up to 8 of the 10 tests in the runs of D1 failed under load, all after a `findByRole` wait. The other blocks in the file passed 3 of 3 loaded runs and stay unchanged. | Evidence: #550 scope ("check the other tests in the same block") and the runs in D1 |
| D4 | How do the tests become deterministic? | After each `findByRole` wait in the block, let React finish its pending effects with `await act(async () => {})`, through one small helper in the block. A probe with this change passed 12 of 12 runs under the same load. Narrowing the fake timers to `setTimeout` alone did not help: it still failed every loaded run. | Evidence: probe runs in this brainstorm |
| D5 | Does the app or its events socket change? | No. The change touches only `web/src/Access.test.tsx`. `eventsSocket.ts`, `Access.tsx` and `fakeWebSocket.ts` stay as they are, and no timeout is raised. | Evidence: #550 scope (out) |
| D6 | Does any spec change? | No. No requirement covers test timing, so the change sets `skip_specs: true`. | Evidence: `openspec/specs/` search for test-timing requirements |
| D7 | How does the build prove the tests no longer depend on load? | Run the events-socket block 20 times in a row under synthetic load (24 busy loops on 8 cores) with no failures, then run `mise run check` once with no load, and record both results in the pull request. Add no mise task and no CI job: a stress job would cost CI time on every pull request for a single bug. | Assumption |

## Changes from the story

- Added: the fix covers all 9 tests in the events-socket block, not only the 2 the issue names, because most of them share the cause (D3).

Confirmed by user: yes

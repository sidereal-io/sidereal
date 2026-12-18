**Why:** The test `a_check_past_the_tick_does_not_delay_the_heartbeat_check` in `server/crates/server/tests/events.rs` fails in about one run in five when the server tests run on a busy machine, so `mise run check-server` and CI's `server` job report failures that are not faults, and it already failed CI on #596, which changed nothing in `server/`.

## Story

#597 heartbeat-check-test-flaky-under-load — the heartbeat-check test in events.rs passes whatever the machine's load: https://github.com/sidereal-io/sidereal/issues/597

## Decisions

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | Does the failure reproduce, and with what message? | Yes. Under 24 busy loops on 8 cores, the test failed in 3 of 14 runs of the whole `events` test binary (`cargo test -p sidereal-server --test events`), each time at `events.rs:980` with `[] Closed(Error)`, as in CI. Run alone under the same load, it passed 6 of 6. | Evidence: runs in this brainstorm |
| D2 | Why does the check before the Asset message fail? | Not lateness: the test releases the first lock at 5.50 s, inside the check's 3 s limit. In a failed run's PostgreSQL log, the check gets its lock on `public.sessions` at the release, the second lock gets the table 1 ms later, and the check then waits again while it parses its query anew. PostgreSQL does this when a statement's cached plan is invalidated while it waits for a lock: it lets the lock go and asks again, so the check loses its place to the second lock. The invalidation most likely comes from the other tests in the binary, which create databases and tables at the same time; that is why the test passes alone. | Evidence: PostgreSQL log (`log_lock_waits`, `log_min_duration_statement = 0`) and `pg_locks` snapshots of failed runs |
| D3 | Does preparing the check's statement on every pool connection fix it? | No. The test's 10 `warm` messages assume that a connection without the prepared statement is the risk, but the check in the logged failure had its statement prepared. A prototype that prepared it on all five pool connections at once failed 5 of 9 loaded runs. | Evidence: the PostgreSQL log in D2 and prototype runs |
| D4 | Do the other tests that hold a lock on `public.sessions` in the `asset_messages` module share the cause? | No. `a_session_check_that_stalls_before_a_message_closes_with_1011` and `revocation_while_postgresql_stalls_closes_with_1011_after_the_tick` hold one lock and expect the check to stall. A check that loses its place only stalls longer. Neither failed in 56 loaded runs of the binary. They stay as they are. | Evidence: `server/crates/server/tests/events.rs` and the runs in this brainstorm |
| D5 | Does the app, `EventTiming` or any spec change? | No. The change touches only `server/crates/server/tests/events.rs`. No requirement covers test timing, so the change sets `skip_specs: true`. | Evidence: #597 scope (out) and the `instance-access` spec |

## Changes from the story

- Changed: the packet asks why the check runs out of time on a slow machine. It does not run out of time because the machine is slow: it loses its place in PostgreSQL's lock queue (D2).

Confirmed by user: no

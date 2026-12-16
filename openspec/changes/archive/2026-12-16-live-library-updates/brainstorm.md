<!-- Plain language: Write questions and answers so a reader without the conversation can understand each decision and its source. Keep the confirmation marker exactly as written. -->

## Story

#530 live-library-updates — the library updates by itself as images finish processing.
https://github.com/sidereal-io/sidereal/issues/530

## Decisions

<!-- One row per resolved question, in the order they were settled.
Source: User (the user decided) | Evidence: <where> (code or a document settled it) | Evidence: #<n> comment (<author>, <date>) (a comment the user confirmed) | Assumption (neither did) -->

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | Does the events socket's rule "the server SHALL send no other text or binary message" have to change? | Yes. The socket today sends only `{"type":"heartbeat"}`; this change adds library events to it, so that requirement in `instance-access` is modified, not added beside. | Evidence: `openspec/specs/instance-access/spec.md`, "The socket carries a heartbeat" |
| D2 | Can the server pass events from the worker and the upload to the sockets inside its own process? | Yes. One server process serves each database, so an event never has to cross processes. | Evidence: `docs/decisions/ADR-022-processing-goals-queue-in-postgresql.md` |
| D3 | Does a derived Asset, such as a preview, raise an "asset added" event? | No. The library lists originals only, so only a new original is announced. | Evidence: `openspec/specs/asset-library/spec.md`, "The administrator can list library Assets" |
| D4 | Does a repeat upload, answered 409, raise an event? | No. It adds no Asset and changes no goal. | Evidence: `openspec/specs/processing-goals/spec.md`, "The upload records the goal with the Asset" |
| D5 | Do the goal changes made by the start step raise events? | No. The start step runs before the server answers requests, so no socket is open. The library's first load shows the result. | Evidence: `openspec/specs/processing-goals/spec.md`, "A start runs again every goal that is not satisfied" |
| D6 | Where does a new Asset appear in the library? | At the end. The list is ordered by ingest time, oldest first, so a new original usually sorts last. Two uploads that run at the same time can commit in the other order from their ingest times, so the next list load can swap their cards; that load's order is the list's. | Evidence: `server/crates/core/src/assets.rs` (`ORDER BY v.ingested_at, a.id`) |
| D7 | Which sockets receive an event? | Every open events socket. Sidereal has one administrator, and each of their open tabs holds its own socket. | Evidence: `openspec/specs/web-shell/spec.md`, "The signed-in view holds the events socket open" |
| D8 | Which screens update live from events: only the library, or the asset page too? | The library only. The asset page shows the current state each time it is opened; live updates there would be a later story. | User |
| D9 | Which goal changes send an event: every change the worker makes, or only the final state? | Every change the worker makes (to Running, and to the final state) asks for a message, so the Library follows the goal without reloading. Each message shows the Asset as it is when the server reads it, so a goal that finishes before that read shows Done without Running first. | Assumption |
| D10 | Does an event carry the Asset's whole list entry, or only a notice that makes the library reload the list? | The whole list entry, the same fields `GET /api/assets` gives, so the library adds or replaces one card with no extra request, and the preview appears when the goal finishes. | Assumption |
| D11 | Should the library show an indicator while its socket is down and it is not updating live? | No indicator in this story. The library catches up when the socket reconnects. | Assumption |
| D12 | How does the library catch up after the socket reconnects? | It reloads the whole list each time the socket opens again, which covers every change it missed. | Assumption |

## Changes from the story

None. The story stands as written; D8 keeps live updates to the library screen, which its scope already says.

Confirmed by user: yes

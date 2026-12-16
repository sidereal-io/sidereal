<!-- Plain language: Write questions and answers so a reader without the conversation can understand each decision and its source. Keep the confirmation marker exactly as written. -->

## Story

#527 processing-state-survives-restart — Nova sees each image's processing state, and processing finishes after a restart.
https://github.com/sidereal-io/sidereal/issues/527

## Decisions

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | When does the upload answer? | Once the Asset and its version are committed. No Operator runs before the answer, so the 201 body has `preview_url` `null`, and reading the Asset straight after has no facets yet. | Evidence: #527 packet, Scope |
| D2 | What is the processing goal? | One goal per new original's version: "processed", which covers the file-size, header and preview runs. Its state is `pending`, `running`, `blocked`, `satisfied` or `needs_attention`. | Evidence: #527 packet, Scope; #356 shared decision 4 |
| D3 | Where do goals wait for a worker? | In a durable queue in PostgreSQL, with no external broker. | Evidence: #527 packet, Scope |
| D4 | What happens at startup? | The server re-checks every goal that is not `satisfied`, including `needs_attention` goals and goals left `running` when the server stopped, and runs it again. | Evidence: #527 packet, Scope |
| D5 | What does a re-run skip? | A derived output already finished for the same input version hash and the same Operator id and version is reused, not made again. | Evidence: #527 packet, Scope |
| D6 | What does an Operator failure do to the goal? | The goal becomes `needs_attention` and keeps the Operator's message. The goal's other runs still run, as a failed run never stops the next one today. | Evidence: #527 packet, Scope; `openspec/specs/image-upload/spec.md` ("A failed Operator run does not fail the upload") |
| D7 | Does the Library update by itself when a goal changes state? | No. The Library and the asset page show the state as of their last load. Live updates belong to #530, which is blocked by this story. | Evidence: #530 packet |
| D8 | What is out of scope? | The memory-budget worker pool (#591), processing policies, selectors, a periodic sweep and a retry button. | Evidence: #527 packet, Scope |
| D9 | Does a repeat upload (409) re-queue the existing Asset's goal? | No. A repeat upload runs nothing and changes no goal, as today. | Assumption |
| D10 | Which words does Nova see for the states? | Pending, Running, Blocked, Done (for `satisfied`) and Needs attention, in the Library and on the asset page. | Evidence: #527 packet, first line of the body |
| D11 | Does an Operator that does not accept the version stop the goal from being satisfied? | No. Core records no run for it, and the goal can still become `satisfied`. | Assumption |
| D12 | What does each goal state mean? | `pending`: waiting for a worker. `running`: a worker is carrying it out. `blocked`: it cannot run for a reason outside the image (D14), and runs at the next start once that reason is gone. `satisfied`: every run it needs has succeeded. `needs_attention`: a run failed, and the goal keeps that run's message. Recorded in `openspec/glossary.md`. | User (confirmed with the ledger) |
| D13 | Do originals uploaded before this change get a goal? | Yes. Each existing original version gets a `pending` goal. The next start reuses its finished runs and makes only what is missing, such as a preview, so every image in the Library has a state. This reverses today's rule that images saved before a change get no preview. | Assumption |
| D14 | What puts a goal in the `blocked` state? | The server cannot run it for a reason outside the image, such as no managed storage or an Operator that is not registered. It runs at the next start once the cause is gone. `blocked` means "fix the server"; `needs_attention` means "this image's run failed". | Assumption |
| D15 | What does Nova see when a goal needs attention? | The asset page shows Needs attention and each failed run's message, such as "the TIFF image type is not supported". The Library shows only the state word. No file path or driver error reaches the page. This replaces the asset-page requirement "The asset page shows no processing failure". | Assumption |

## Changes from the story

- Added: originals uploaded before this change get a `pending` goal (D13), so older images show a state and get any missing preview. The packet's scope names goals for new versions only.

Confirmed by user: yes

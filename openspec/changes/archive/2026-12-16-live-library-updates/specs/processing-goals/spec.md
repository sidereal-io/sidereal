<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## ADDED Requirements

### Requirement: The worker announces each state it sets

Each time the worker takes a goal and sets it `running`, and each time the goal's task returns, whatever state it returns, the server SHALL send the Asset message of that goal's Asset, as the asset-library capability describes. A goal task that ends without returning, because it panicked or the server stopped it, SHALL send no second message. The goal changes made by a start SHALL send no message.

#### Scenario: Running, then done
- **WHEN** Sam has the socket open, a host's goal names first a test Operator that does not end until the test releases it, the worker is busy with the goal of `m31.jpg`, Nova uploads `nebula.png`, the socket receives the upload's Asset message for `nebula.png` with `processing` `pending`, and the test then releases the Operator for `m31.jpg` only
- **THEN** before the test releases the Operator for `nebula.png`, the socket receives an Asset message for `nebula.png` with `processing` `running`
- **AND** after the release, it receives a message for `nebula.png` with `processing` `satisfied`, and every message for it after that one also has `processing` `satisfied`

#### Scenario: A goal that needs attention
- **WHEN** Sam has the socket open, and Nova uploads `cmyk.tif`, whose preview run fails
- **THEN** the last Asset message the socket receives for `cmyk.tif` has `processing` `needs_attention` and `preview_url` `null`

#### Scenario: The preview arrives with the final state
- **WHEN** Sam has the socket open, and Nova uploads `m42.tif`, whose preview run succeeds
- **THEN** the last Asset message the socket receives for `m42.tif` has `processing` `satisfied` and `preview_url` `/api/assets/<id>/preview`

#### Scenario: The final state cannot be recorded
- **WHEN** Sam has the socket open, PostgreSQL refuses every update of a goal to a state other than `running`, and Nova uploads `m42.tif`, whose preview run succeeds
- **THEN** the last Asset message the socket receives for `m42.tif` has `processing` `running` and `preview_url` `/api/assets/<id>/preview`

#### Scenario: A start sends nothing
- **WHEN** the server starts with no `storage.root` over a database that holds the `pending` goal of `nebula.png`, and Sam then opens the socket and waits 70 seconds
- **THEN** the goal is `blocked`, and every text message the socket receives is `{"type":"heartbeat"}`

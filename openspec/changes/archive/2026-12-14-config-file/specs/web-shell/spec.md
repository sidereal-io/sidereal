<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## MODIFIED Requirements

### Requirement: The web shell reaches the server through its own origin

In development, the web shell SHALL request the server's health at `/healthz` and the access routes and the events socket under `/api` on its own origin. Its dev server SHALL forward `/healthz` and `/api`, WebSocket upgrades included, to `http://localhost:5000`, or to `SIDEREAL_DEV_PROXY_TARGET` when the end-to-end runner sets it, and SHALL keep the browser's `Host` header. The server needs no cross-origin settings for the web shell.

#### Scenario: The browser asks the web shell's origin

- **WHEN** a user opens the web shell's home page at `http://localhost:5173`
- **THEN** every health and access request the browser sends goes to `http://localhost:5173`

#### Scenario: The dev server forwards to the server

- **WHEN** the server and the web shell are both running
- **AND** a tester runs `curl -s http://localhost:5173/healthz`
- **THEN** the output is `{"status":"ok"}`

#### Scenario: The dev server forwards the access routes

- **WHEN** the server and the web shell are both running against an unclaimed database
- **AND** a tester runs `curl -s http://localhost:5173/api/claim`
- **THEN** the output is `{"open":true}`

#### Scenario: The dev server forwards the events socket

- **WHEN** the server and the web shell are both running and Sam is signed in at `http://localhost:5173`
- **AND** the page opens a WebSocket to `ws://localhost:5173/api/events`
- **THEN** the upgrade answers 101 and the socket receives `{"type":"heartbeat"}` within 35 seconds

#### Scenario: The end-to-end runner names another server

- **GIVEN** nothing listens on port 5000
- **WHEN** a tester starts the server with `--config` on a `sidereal.toml` that sets `port = 5901` in its `[http]` section, and the web shell with `SIDEREAL_DEV_PROXY_TARGET=http://localhost:5901` and `--port 5902`
- **AND** runs `curl -s http://localhost:5902/healthz`
- **THEN** the output is `{"status":"ok"}`

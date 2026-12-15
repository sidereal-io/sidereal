# web-shell Specification

## Purpose

The web shell is Sidereal's user interface in `web/`. It installs and runs on its own, and shows live state from the server, starting with the server's health.

## Requirements

### Requirement: The web shell pins its pnpm release

`web/package.json` SHALL name one exact pnpm 12 release in its `packageManager` field. Any pnpm 12 release run in `web/` SHALL run the pinned release instead. `web/pnpm-lock.yaml` SHALL record the pinned release and its hashes.

#### Scenario: The pin names one exact release

- **WHEN** a reviewer reads the `packageManager` field of `web/package.json`
- **THEN** the value matches `pnpm@12.<minor>.<patch>`, where `<minor>` and `<patch>` are numbers

#### Scenario: Another pnpm 12 release runs the pinned one

- **WHEN** a contributor runs `pnpm --version` in `web/` with a pnpm 12 release other than the pinned one on `PATH`
- **THEN** the output is the release that `packageManager` names

#### Scenario: The lockfile records the pinned release

- **WHEN** a reviewer reads `web/pnpm-lock.yaml`
- **THEN** it lists `pnpm` under `packageManagerDependencies`, at the release that `packageManager` names

### Requirement: pnpm verifies the pinned release before running it

pnpm SHALL refuse to run the pinned release when its download does not match the hashes in `web/pnpm-lock.yaml`.

#### Scenario: The lockfile hash does not match the download

- **WHEN** a tester changes the hash recorded for the pinned `pnpm` package in `web/pnpm-lock.yaml`
- **AND** runs `pnpm --version` in `web/` with an empty pnpm cache
- **THEN** the command exits with a non-zero status
- **AND** it prints no version number

### Requirement: The home screen shows the server's health

The web shell's home screen SHALL show exactly one of three health states:

- **checking**, before the first health check finishes;
- **healthy**, when the last check got status 200 and a JSON body whose `status` field is `"ok"`;
- **unreachable**, when the last check got any other result, including a network error, another status, a body that is not that JSON, or no answer within 5 seconds.

The screen SHALL show the state's name as visible text.

#### Scenario: The server is running

- **WHEN** the server is running and a user opens the web shell's home page
- **THEN** the page shows the text `healthy` within 5 seconds

#### Scenario: The server is not running

- **WHEN** nothing listens on the server's port and a user opens the web shell's home page
- **THEN** the page shows the text `unreachable` within 5 seconds

#### Scenario: The server does not answer

- **WHEN** a stub on the server's port accepts connections to `GET /healthz` but never answers
- **AND** a user opens the web shell's home page
- **THEN** the page shows the text `unreachable` within 10 seconds

### Requirement: The home screen shows no text from the health response

The home screen SHALL NOT show any text taken from the server's response.

#### Scenario: The server answers with an unexpected body

- **WHEN** a stub on the server's port answers `GET /healthz` with status 200 and the body `{"status":"<b>degraded</b>"}`
- **AND** a user opens the web shell's home page
- **THEN** the page shows the text `unreachable`
- **AND** the page text does not contain `degraded`

### Requirement: The home screen keeps checking while it is open

The home screen SHALL check the server's health again 5 seconds after each check finishes. It SHALL keep checking for as long as the page is open. It SHALL update the shown state after each check, with no reload.

#### Scenario: The server starts after the page opens

- **WHEN** the page shows `unreachable`, and the server then starts
- **THEN** the page shows `healthy` within 10 seconds of the server listening, without a reload

#### Scenario: The server stops while the page is open

- **WHEN** the page shows `healthy`, and the server then stops
- **THEN** the page shows `unreachable` within 10 seconds, without a reload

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

### Requirement: The web shell's dev server allows no cross-origin reads

The web shell's dev server SHALL NOT send an `Access-Control-Allow-Origin` header on any response. This covers the responses it forwards from the server. A page from another origin therefore cannot read what the dev server serves.

#### Scenario: Another local origin asks for the server's health

- **WHEN** the server and the web shell are both running
- **AND** a tester runs `curl -si -H 'Origin: http://localhost:3000' http://localhost:5173/healthz`
- **THEN** the response headers contain no `Access-Control-Allow-Origin` header

#### Scenario: Another local origin sends a preflight request

- **WHEN** the web shell is running
- **AND** a tester runs `curl -si -X OPTIONS -H 'Origin: http://localhost:3000' -H 'Access-Control-Request-Method: GET' http://localhost:5173/healthz`
- **THEN** the response headers contain no `Access-Control-Allow-Origin` header

### Requirement: The web shell's dev server stays on this machine

The web shell's dev server SHALL listen on loopback addresses only. It SHALL listen on port 5173 unless its command names another port; only the end-to-end runner names one. When its port is taken, the dev server SHALL stop with an error instead of listening on another port.

#### Scenario: A contributor starts the web shell

- **WHEN** a contributor starts the web shell with port 5173 free
- **AND** a tester lists listening TCP sockets with `ss -ltnp`
- **THEN** the web shell's dev server listens on port 5173
- **AND** every address it listens on is `127.0.0.1` or `[::1]`

#### Scenario: Port 5173 is taken

- **WHEN** another process listens on port 5173, and a contributor runs `mise run web`
- **THEN** the command exits with a non-zero status
- **AND** the web shell's dev server listens on no port

### Requirement: The health screen has unit tests

The web shell SHALL have unit tests for its health screen. The tests SHALL check that the screen shows `healthy` for status 200 with the body `{"status":"ok"}`. They SHALL also check that it shows `unreachable` for a status other than 200.

The tests SHALL run without a server, without a browser, and without network access. They SHALL replace the screen's health request with a stub.

#### Scenario: The tests run with no server

- **WHEN** nothing listens on port 5000, and a contributor runs `pnpm test` in `web/`
- **THEN** the command exits with status 0
- **AND** the test report lists at least two passing tests for the health screen

#### Scenario: The healthy check breaks

- **WHEN** a tester changes the health screen so that status 200 with `{"status":"ok"}` shows `unreachable`
- **AND** runs `pnpm test` in `web/`
- **THEN** the command exits with a non-zero status

#### Scenario: The unreachable check breaks

- **WHEN** a tester changes the health screen so that any status shows `healthy`
- **AND** runs `pnpm test` in `web/`
- **THEN** the command exits with a non-zero status

### Requirement: The web shell installs without a root npm project

The web shell SHALL live in `web/`, with its own `package.json` and `pnpm-lock.yaml`. Git SHALL track both files. The web shell SHALL install and run with no `package.json` or `package-lock.json` at the repo root. The repo root SHALL have neither file.

#### Scenario: The web shell installs from a fresh clone

- **WHEN** a contributor clones the repo and runs `pnpm --dir web install --frozen-lockfile`
- **THEN** the command exits with status 0
- **AND** the repo root has no `node_modules` folder

#### Scenario: The manifest and lockfile are tracked

- **WHEN** a reviewer runs `git ls-files web/package.json web/pnpm-lock.yaml`
- **THEN** the output lists both files

#### Scenario: The repo root has no npm project

- **WHEN** a reviewer runs `git ls-files package.json package-lock.json`
- **THEN** the output is empty

### Requirement: The web shell serves its own fonts

The web shell SHALL serve the font files for Inter and Atkinson Hyperlegible Mono from its own origin. It SHALL register each font under the family name that `DESIGN.md`'s font tokens put first: `Inter` and `Atkinson Hyperlegible Mono`. It SHALL NOT load a font, or anything else, from another origin.

#### Scenario: Inter loads from the web shell

- **WHEN** a user opens the web shell's home page
- **AND** `await document.fonts.ready` resolves in the browser console
- **THEN** `[...document.fonts].some(f => f.family === "Inter" && f.status === "loaded")` returns `true` in the browser console
- **AND** the browser's network log shows that the Inter font file came from the web shell's origin

#### Scenario: The mono font is registered

- **WHEN** a user opens the web shell's home page
- **THEN** `[...document.fonts].some(f => f.family === "Atkinson Hyperlegible Mono")` returns `true` in the browser console

#### Scenario: Nothing loads from another origin

- **WHEN** a user opens the web shell's home page
- **AND** `await document.fonts.ready` resolves in the browser console
- **THEN** the browser's network log shows no request to any origin other than the web shell's

### Requirement: The health screen uses the design tokens

The health screen SHALL take its page background, its text color, and its font family from the token file, not from values written in its own styles. It SHALL use `obsidian-950` for the page background, `obsidian-100` for text, and `font-family-sans` for the font.

#### Scenario: The screen shows the token values

- **WHEN** a user opens the web shell's home page
- **THEN** `getComputedStyle(document.body).backgroundColor` returns `rgb(11, 10, 15)`
- **AND** `getComputedStyle(document.body).color` returns `rgb(245, 244, 239)`
- **AND** `getComputedStyle(document.body).fontFamily` starts with `Inter`

#### Scenario: A token change reaches the screen

- **WHEN** a tester changes `obsidian-950` to `#200000` in `DESIGN.md`, runs the generator, and reloads the home page
- **THEN** `getComputedStyle(document.body).backgroundColor` returns `rgb(32, 0, 0)`

### Requirement: The home screen shows the access state

The home screen SHALL show an access section beside the health status. The section SHALL show exactly one of three views. It shows the claim form while `GET /api/claim` answers open. It shows the sign-in form while the claim is closed and `GET /api/session` answers 401. It shows the signed-in user's username and a button labelled `Sign out` while `GET /api/session` answers 200. Before the first answers arrive it SHALL show none of the three.

#### Scenario: Unclaimed instance

- **WHEN** `GET /api/claim` answers `{"open":true}` and a user opens the home page
- **THEN** the page shows a form with a `Claim` button and no `Sign in` or `Sign out` button

#### Scenario: Signed out

- **WHEN** `GET /api/claim` answers `{"open":false}`, `GET /api/session` answers 401, and a user opens the home page
- **THEN** the page shows a form with a `Sign in` button and no `Claim` button

#### Scenario: Signed in

- **WHEN** `GET /api/session` answers `{"username":"sam","role":"admin"}` and a user opens the home page
- **THEN** the page shows the text `sam` and a `Sign out` button and no form

### Requirement: The access section shows an error when it cannot read the state

When `GET /api/claim` or `GET /api/session` fails with a network error or a status the section does not expect, the access section SHALL show the text `Something went wrong` and no form.

#### Scenario: The server is unavailable

- **WHEN** `GET /api/claim` answers 503 and a user opens the home page
- **THEN** the page shows the text `Something went wrong` and no `Claim`, `Sign in` or `Sign out` button

### Requirement: The access forms move between views

Each access form SHALL have a username field, a password field and one submit button, labelled `Claim` or `Sign in`. A submitted claim that succeeds SHALL show the sign-in form. A sign-in that succeeds SHALL show the username. A sign-out SHALL show the sign-in form.

#### Scenario: Claim succeeds

- **WHEN** the page shows the claim form and the user submits it and `POST /api/claim` answers 201
- **THEN** the page shows the sign-in form

#### Scenario: Sign-out

- **WHEN** the page shows `sam` and the user presses `Sign out` and `DELETE /api/session` answers 204
- **THEN** the page shows the sign-in form

### Requirement: A refused claim or sign-in shows a fixed message

A claim or sign-in the server refuses SHALL show the text `Invalid username or password` for a 400 or 401 and `Something went wrong` otherwise, except as the requirement "A limited sign-in shows the wait" says for a 429, and SHALL NOT show any text taken from the server's response.

#### Scenario: Sign-in fails

- **WHEN** the page shows the sign-in form and the user submits it and `POST /api/session` answers 401 with `{"error":"<b>nope</b>"}`
- **THEN** the page shows the text `Invalid username or password`, still shows the sign-in form, and does not contain `nope`

### Requirement: A limited sign-in shows the wait

A sign-in answered 429 SHALL show `Too many failed sign-ins. Try again in N seconds.` when `Retry-After` holds a whole number of seconds under 60, and `Too many failed sign-ins. Try again in N minutes.` when it holds 60 or more, with N the seconds divided by 60 and rounded up. When N is 1 the unit SHALL be `second` or `minute`.

#### Scenario: Sign-in is limited for seconds

- **WHEN** the page shows the sign-in form and the user submits it and `POST /api/session` answers 429 with `Retry-After: 30` and `{"error":"<b>nope</b>"}`
- **THEN** the page shows the text `Too many failed sign-ins. Try again in 30 seconds.`, still shows the sign-in form with its `Sign in` button enabled, and does not contain `nope`

#### Scenario: Sign-in is limited for minutes

- **WHEN** the page shows the sign-in form and the user submits it and `POST /api/session` answers 429 with `Retry-After: 3300`
- **THEN** the page shows the text `Too many failed sign-ins. Try again in 55 minutes.`

#### Scenario: A wait just over a minute rounds up

- **WHEN** the page shows the sign-in form and the user submits it and `POST /api/session` answers 429 with `Retry-After: 61`
- **THEN** the page shows the text `Too many failed sign-ins. Try again in 2 minutes.`

#### Scenario: A one-second wait

- **WHEN** the page shows the sign-in form and the user submits it and `POST /api/session` answers 429 with `Retry-After: 1`
- **THEN** the page shows the text `Too many failed sign-ins. Try again in 1 second.`

### Requirement: A limited sign-in with no usable wait says to try later

When `Retry-After` is missing or is not a whole number of seconds, a sign-in answered 429 SHALL show `Too many failed sign-ins. Try again later.` After a 429 the sign-in form SHALL stay on screen and usable.

#### Scenario: A limit with no usable wait

- **WHEN** the page shows the sign-in form and the user submits it and `POST /api/session` answers 429 with no `Retry-After` header
- **THEN** the page shows the text `Too many failed sign-ins. Try again later.` and still shows the sign-in form

### Requirement: The access section uses the design tokens

The access section SHALL take every color, size, radius and font from the token file, using a semantic token wherever one exists for the role. The submit button SHALL use `color-action-primary` with a `color-text-on-action` label and `radius-4`. Each field SHALL use `radius-4`, a `border-width-1` border in `color-border-hairline`, `obsidian-900` as its background, and `color-text-body` text.

#### Scenario: The submit button shows the token values

- **WHEN** the page shows the claim or sign-in form
- **THEN** the submit button's computed background color is `rgb(124, 58, 237)` and its border radius is `4px`

#### Scenario: The access stylesheet uses the semantic tokens

- **WHEN** a reviewer runs `grep -cE 'var\(--sr-(violet-600|white|obsidian-100|obsidian-400|obsidian-800)\)' web/src/Access.css`
- **THEN** the output is `0`

### Requirement: The access section has unit tests

The access section SHALL have unit tests that run with no server, with `fetch` and `WebSocket` replaced by stubs, covering the unclaimed, signed-out, signed-in and unavailable states and the claim, failed sign-in, limited sign-in and sign-out transitions. `pnpm test` in `web/` SHALL run them.

#### Scenario: The tests run with no server

- **WHEN** a contributor runs `pnpm test` in `web/` with nothing listening on the server's port
- **THEN** every access test passes

#### Scenario: A state breaks

- **WHEN** a contributor makes the signed-in state render the sign-in form and runs `pnpm test`
- **THEN** at least one access test fails

### Requirement: The access tests cover limited sign-ins and the socket

The limited sign-in tests SHALL cover a wait in seconds, a wait in minutes, and a 429 with no usable `Retry-After`. The access tests SHALL also cover the socket: opening it on sign-in, closing it on sign-out, and a silent socket. They SHALL cover a 1008 close, and a close that is not 1008 followed by a 401 and by a 200.

#### Scenario: The close handling breaks

- **WHEN** a contributor makes a 1008 close reopen the socket instead of showing the sign-in form, and runs `pnpm test`
- **THEN** at least one access test fails

#### Scenario: The wait message breaks

- **WHEN** a contributor makes a 429 from `POST /api/session` show `Invalid username or password` and runs `pnpm test`
- **THEN** at least one access test fails

### Requirement: The signed-in view holds the events socket open

While the access section shows a signed-in user, the web shell SHALL hold one WebSocket open to `/api/events` on its own origin. It SHALL open the socket when it starts to show the signed-in view, and SHALL close it on sign-out or when it stops showing that view. It SHALL hold no socket in any other view.

#### Scenario: Signing in opens the socket

- **WHEN** the page shows the sign-in form and a sign-in succeeds
- **THEN** the page opens one WebSocket to `/api/events` on its own origin

#### Scenario: Signing out closes the socket

- **WHEN** the page shows `sam` with the socket open, and the user presses `Sign out` and `DELETE /api/session` answers 204
- **THEN** the page closes the socket and opens no other

#### Scenario: Signing out while waiting to ask

- **WHEN** the page shows `sam`, the socket closes with code 1006, and within 5 seconds the user presses `Sign out` and `DELETE /api/session` answers 204
- **THEN** the page shows the sign-in form, sends no `GET /api/session`, and opens no new WebSocket

#### Scenario: No socket while signed out

- **WHEN** `GET /api/claim` answers `{"open":false}`, `GET /api/session` answers 401, and a user opens the home page
- **THEN** the page opens no WebSocket

### Requirement: A policy close shows the sign-in form

When the server closes the socket with code 1008, the access section SHALL show the sign-in form at once, with no message, and SHALL NOT open the socket again.

#### Scenario: Signed out elsewhere

- **WHEN** the page shows `sam` and the server closes the socket with code 1008
- **THEN** the page shows the sign-in form, shows no `Sign out` button, and opens no new WebSocket

### Requirement: Any other close asks the server before it reconnects

When the socket closes with any code other than 1008, or fails to open, the access section SHALL keep showing the signed-in view. 5 seconds later it SHALL send `GET /api/session`. A 401 SHALL show the sign-in form. A 200 SHALL open the socket again. Any other answer, or a network error, SHALL wait 5 seconds and ask again.

#### Scenario: The server restarts

- **WHEN** the page shows `sam`, the socket closes with code 1006, and 5 seconds later `GET /api/session` answers 200
- **THEN** the page still shows `sam` and opens a new WebSocket to `/api/events`

#### Scenario: Signed out while disconnected

- **WHEN** the page shows `sam`, the socket closes with code 1006, and 5 seconds later `GET /api/session` answers 401
- **THEN** the page shows the sign-in form and opens no new WebSocket

#### Scenario: The database is down

- **WHEN** the page shows `sam`, the socket closes with code 1011, `GET /api/session` answers 503 after 5 seconds, and answers 200 after 10 seconds
- **THEN** the page shows `sam` throughout, and opens a new WebSocket after the 200

#### Scenario: Before the first ask

- **WHEN** the page shows `sam` and the socket closes with code 1006
- **THEN** for the next 5 seconds the page still shows `sam` and sends no `GET /api/session`

### Requirement: A silent socket counts as closed

When the open socket has delivered no message for 60 seconds, the access section SHALL close it and act as for a close with a code other than 1008.

#### Scenario: The heartbeat stops

- **WHEN** the page shows `sam`, the socket is open, and no message arrives on it for 60 seconds
- **THEN** the page closes the socket, and 5 seconds later sends `GET /api/session`

#### Scenario: Heartbeats keep the socket

- **WHEN** the page shows `sam` and a `{"type":"heartbeat"}` message arrives every 30 seconds for 3 minutes
- **THEN** the page keeps the same socket open and sends no `GET /api/session`

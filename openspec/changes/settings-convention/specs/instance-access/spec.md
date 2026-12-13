## MODIFIED Requirements

### Requirement: The session cookie is scoped to the browser

The `sidereal_session` cookie SHALL carry the attributes `HttpOnly`, `SameSite=Lax`, `Path=/` and `Max-Age=2592000`. It SHALL carry `Secure` when and only when the request's resolved scheme is HTTPS, as the requirement "The scheme and the client address come from a trusted proxy" defines it. This applies to every `sidereal_session` cookie the server sets: after sign-in, on the refresh of a guarded request, on a cleared stale cookie, and on sign-out.

#### Scenario: Cookie attributes after sign-in
- **WHEN** Sam signs in from a peer that is not a trusted proxy, with no forwarded headers
- **THEN** the `Set-Cookie` header names `sidereal_session`, contains `HttpOnly`, `SameSite=Lax`, `Path=/` and `Max-Age=2592000`, and does not contain `Secure`

#### Scenario: Cookie is Secure behind a trusted proxy
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES` naming the peer, and Sam signs in with `X-Forwarded-Proto: https`
- **THEN** the `Set-Cookie` header contains `Secure`, along with `HttpOnly`, `SameSite=Lax`, `Path=/` and `Max-Age=2592000`

#### Scenario: Trusted proxy over plain HTTP
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES` naming the peer, and Sam signs in with `X-Forwarded-Proto: http`
- **THEN** the `Set-Cookie` header does not contain `Secure`

#### Scenario: Sign-out behind a trusted proxy
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES` naming the peer, and Sam sends `DELETE /api/session` with the cookie from sign-in and `X-Forwarded-Proto: https`
- **THEN** the status is 204 and the cleared `sidereal_session` cookie contains `Secure` and `Max-Age=0`

### Requirement: An allowed origin matches the Host header or the list

An origin SHALL be allowed when its host and port equal the request's `Host` header, or when it is listed in `SIDEREAL_HTTP_ALLOWED_ORIGINS`. Hosts compare case-insensitively. A port of 80 or 443 counts as no port, on both sides. The scheme is not compared against `Host`.

#### Scenario: Same host, default port
- **WHEN** a caller sends `POST /api/session` with correct credentials, once with `Host: photos.example` and `Origin: https://photos.example:443`, and once with `Host: photos.example:443` and `Origin: https://photos.example`
- **THEN** both statuses are 200

#### Scenario: A listed origin
- **WHEN** the server started with `SIDEREAL_HTTP_ALLOWED_ORIGINS=https://photos.example` and a caller sends `POST /api/session` with correct credentials, `Host: app:5000` and `Origin: https://photos.example`
- **THEN** the status is 200

### Requirement: Extra allowed origins come from the environment

`SIDEREAL_HTTP_ALLOWED_ORIGINS` is optional. When set, it SHALL hold a comma-separated list of origins, each `scheme://host` or `scheme://host:port` with a scheme of `http` or `https`, spaces around an item ignored. Unset or empty SHALL mean no extra origin. A listed port of 80 or 443 SHALL match an `Origin` that omits it.

#### Scenario: Unset
- **WHEN** the server starts with `SIDEREAL_HTTP_ALLOWED_ORIGINS` unset
- **THEN** it starts, and only same-origin state-changing requests are allowed

#### Scenario: A list
- **WHEN** the server starts with `SIDEREAL_HTTP_ALLOWED_ORIGINS=https://photos.example, http://localhost:5173`
- **THEN** it starts, and a `POST /api/session` with `Origin: http://localhost:5173` and `Host: app:5000` is not refused with 403

### Requirement: A malformed allowed origin stops the server

An item in `SIDEREAL_HTTP_ALLOWED_ORIGINS` with a path, a trailing slash, a wildcard, another scheme, or no host SHALL stop the server at start, before it touches the database. The message SHALL name `SIDEREAL_HTTP_ALLOWED_ORIGINS` and not the item's value.

#### Scenario: A malformed item
- **WHEN** the server starts with `SIDEREAL_HTTP_ALLOWED_ORIGINS=https://photos.example/`
- **THEN** it exits with a non-zero status before serving, and stderr names `SIDEREAL_HTTP_ALLOWED_ORIGINS`

### Requirement: The recovery command uses the server's database settings and never changes the schema

The command SHALL read `SIDEREAL_DATABASE_URL`, the timeout settings and the TLS settings as the server does, with the same errors for a missing or invalid value. It SHALL check that the database holds the current Sidereal schema before it reads the `users` table. It SHALL apply no migration and create no table. When the database is empty or behind, the command SHALL print one line on stderr that names the cause and says to start the server first, and exit 1.

#### Scenario: An empty database
- **WHEN** `SIDEREAL_DATABASE_URL` names an empty database that no server has started against, and a script runs the command with valid credentials
- **THEN** the exit status is 1, stderr says to start the server first, and the database still holds no `_sqlx_migrations` table

#### Scenario: Missing configuration
- **WHEN** a script runs the command with `SIDEREAL_DATABASE_URL` unset
- **THEN** the exit status is 1 and stderr starts with `missing database configuration`

### Requirement: The recovery command reports other database faults as the server does

For any database fault other than an empty or behind database, such as a database that is not Sidereal's or a rejected login, the command SHALL print the same line the server prints for that fault, and exit 1.

#### Scenario: A database that is not Sidereal's
- **WHEN** `SIDEREAL_DATABASE_URL` names a database that holds another application's tables, and a script runs the command with valid credentials
- **THEN** the exit status is 1, stderr starts with `database is not an empty or owned Sidereal database`, and the database is unchanged

#### Scenario: A host that accepts the connection and never answers
- **WHEN** `SIDEREAL_DATABASE_URL` names a host that accepts the TCP connection and sends nothing, and a script runs the command
- **THEN** within the startup timeout the exit status is 1 and stderr starts with `database unreachable`, the line the server prints for the same host

### Requirement: The command line is checked before anything runs

`siderealctl --help` and `siderealctl reset-admin-password --help` SHALL print the usage on stdout and exit 0 without touching the database. No command, an unknown command, an unknown flag or a flag without its value SHALL print the usage on stderr and exit 2 without touching the database.

#### Scenario: Help
- **WHEN** a script runs `siderealctl --help` with `SIDEREAL_DATABASE_URL` unset
- **THEN** the exit status is 0 and stdout names `reset-admin-password`, `--username` and `--password-stdin`

#### Scenario: Unknown command
- **WHEN** a script runs `siderealctl rotate-keys`
- **THEN** the exit status is 2 and stderr holds the usage

### Requirement: Trusted proxies come from the environment

`SIDEREAL_HTTP_TRUSTED_PROXIES` is optional. When set, it SHALL hold a comma-separated list of IPv4 or IPv6 addresses and CIDR ranges, spaces around an item ignored. Unset or empty SHALL mean no peer is a trusted proxy. A peer is a trusted proxy when its TCP address equals a listed address or lies in a listed range. An item that is not an address or a CIDR range SHALL stop the server at start, before it touches the database. The message SHALL name `SIDEREAL_HTTP_TRUSTED_PROXIES` and not the item's value.

#### Scenario: Unset
- **WHEN** the server starts with `SIDEREAL_HTTP_TRUSTED_PROXIES` unset
- **THEN** it starts, and no peer is a trusted proxy

#### Scenario: A list
- **WHEN** the server starts with `SIDEREAL_HTTP_TRUSTED_PROXIES=127.0.0.1, 172.16.0.0/12, ::1, fd00::/8`
- **THEN** it starts, and a connection from `127.0.0.1`, from `172.18.0.1` or from `::1` is from a trusted proxy, while one from `192.168.1.20` is not

#### Scenario: A malformed item
- **WHEN** the server starts with `SIDEREAL_HTTP_TRUSTED_PROXIES=proxy.example`
- **THEN** it exits with a non-zero status before serving, and stderr names `SIDEREAL_HTTP_TRUSTED_PROXIES` and does not contain `proxy.example`

### Requirement: The scheme and the client address come from a trusted proxy

For every request, the server SHALL resolve a scheme and a client address.

When the peer is not a trusted proxy, the scheme SHALL be HTTP and the client address SHALL be the peer's address.

When the peer is a trusted proxy, the scheme SHALL be HTTPS when `X-Forwarded-Proto` is exactly `https`, compared without regard to case. Any other value, a list of values, or no header SHALL mean HTTP.

#### Scenario: No proxy
- **WHEN** a request arrives from `192.168.1.20`, which is not a trusted proxy, with no forwarded headers
- **THEN** the scheme is HTTP and the client address is `192.168.1.20`

#### Scenario: Proto that is not https
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1` and a request arrives from `172.18.0.1`, once with `X-Forwarded-Proto: http`, once with `X-Forwarded-Proto: https, http`, and once with no `X-Forwarded-Proto`
- **THEN** the scheme is HTTP each time

#### Scenario: Case of the proto value
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1` and a request arrives from `172.18.0.1` with `X-Forwarded-Proto: HTTPS`
- **THEN** the scheme is HTTPS

### Requirement: A trusted proxy's X-Forwarded-For names the client address

When the peer is a trusted proxy, the server SHALL read `X-Forwarded-For` from its last entry to its first. The first entry that is not a trusted proxy SHALL be the client address. An entry that is not an address SHALL count as not trusted, and so SHALL be the client address. When every entry is a trusted proxy, or the header is absent, the client address SHALL be the peer's address.

#### Scenario: One trusted proxy
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1` and a request arrives from `172.18.0.1` with `X-Forwarded-Proto: https` and `X-Forwarded-For: 203.0.113.9`
- **THEN** the scheme is HTTPS and the client address is `203.0.113.9`

#### Scenario: A spoofed entry behind the proxy
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1` and a request arrives from `172.18.0.1` with `X-Forwarded-For: 10.0.0.1, 203.0.113.9`
- **THEN** the client address is `203.0.113.9`, not `10.0.0.1`

#### Scenario: Two trusted proxies in a chain
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.0/16` and a request arrives from `172.18.0.1` with `X-Forwarded-For: 203.0.113.9, 172.18.0.5`
- **THEN** the client address is `203.0.113.9`

#### Scenario: Every entry is trusted
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.0/16` and a request arrives from `172.18.0.1` with `X-Forwarded-For: 172.18.0.5`
- **THEN** the client address is `172.18.0.1`

### Requirement: The server reads neither Forwarded nor X-Forwarded-Host

The server SHALL NOT read the `Forwarded` header. The server SHALL NOT read `X-Forwarded-Host`: the origin check compares against `Host` alone.

#### Scenario: A Forwarded header from a trusted proxy
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1` and a request arrives from `172.18.0.1` with `Forwarded: for=203.0.113.9;proto=https` and no `X-Forwarded-For` or `X-Forwarded-Proto` header
- **THEN** the scheme is HTTP and the client address is `172.18.0.1`

#### Scenario: An X-Forwarded-Host from a trusted proxy
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1` and `SIDEREAL_HTTP_ALLOWED_ORIGINS` unset, and a request from `172.18.0.1` sends `POST /api/session` with correct credentials, `Host: app:5000`, `X-Forwarded-Host: photos.example` and `Origin: https://photos.example`
- **THEN** the status is 403

### Requirement: Forwarded headers from an untrusted peer are refused

A request on any route, web shell files and health probes included, whose peer is not a trusted proxy and which carries an `X-Forwarded-For` or `X-Forwarded-Proto` header SHALL be answered 400 with the body `{"error":"untrusted proxy: set SIDEREAL_HTTP_TRUSTED_PROXIES"}`. The server SHALL do so before the origin check and the session check, without reading the database, and without setting a cookie.

#### Scenario: Forwarded headers with no trusted proxies
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES` unset and a caller sends `POST /api/session` with correct credentials and `X-Forwarded-Proto: https`
- **THEN** the status is 400, the body is `{"error":"untrusted proxy: set SIDEREAL_HTTP_TRUSTED_PROXIES"}`, no cookie is set, and the `sessions` table is unchanged

#### Scenario: Forwarded headers from a peer outside the list
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1` and a caller at another address sends `GET /healthz` with `X-Forwarded-For: 203.0.113.9`
- **THEN** the status is 400 and the body is `{"error":"untrusted proxy: set SIDEREAL_HTTP_TRUSTED_PROXIES"}`

#### Scenario: Refusal wins over the origin check
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES` unset and a caller sends `POST /api/session` with `Origin: http://evil.example` and `X-Forwarded-Proto: https`
- **THEN** the status is 400, not 403

#### Scenario: No forwarded headers, no refusal
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES` unset and a caller sends `GET /healthz` with no forwarded headers
- **THEN** the status is 200

### Requirement: The untrusted-proxy refusal echoes and logs nothing

The response to a request refused for forwarded headers from an untrusted peer SHALL hold nothing taken from the request. The server SHALL write nothing to its log for such a request.

#### Scenario: A refused request leaves no trace
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES` unset and a caller sends `GET /healthz` with `X-Forwarded-For: 203.0.113.9`
- **THEN** the status is 400, no header or body of the response contains `203.0.113.9`, and captured stdout and stderr gain no line

### Requirement: Failed sign-ins are counted per client address

The server SHALL count failed sign-ins for each client address. A failed sign-in SHALL be a `POST /api/session` answered 401. An answer of 400, 429 or 503 SHALL NOT count. An IPv4 client address SHALL be counted by its full address. An IPv6 client address SHALL be counted by its /64 prefix, so every address in one /64 shares one count. Every request whose client address the server could not resolve SHALL share one count, kept apart from every resolved address.

#### Scenario: A malformed body is not a failure
- **WHEN** a caller at `192.168.1.20` sends 25 `POST /api/session` requests whose body is not credentials, each answered 400, and then signs in with correct credentials
- **THEN** the sign-in answers 200

#### Scenario: Two IPv4 addresses are counted apart
- **WHEN** a caller at `192.168.1.20` is limited and a caller at `192.168.1.21` signs in with correct credentials
- **THEN** the second caller's sign-in answers 200

#### Scenario: One IPv6 /64 shares a count
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1`, a request from `172.18.0.1` with `X-Forwarded-For: 2001:db8:1:2::1` fails sign-in, and within the same second a request from `172.18.0.1` with `X-Forwarded-For: 2001:db8:1:2::ffff` signs in with correct credentials
- **THEN** the second request answers 429

#### Scenario: Another IPv6 /64 is counted apart
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1`, a request from `172.18.0.1` with `X-Forwarded-For: 2001:db8:1:2::1` fails sign-in, and within the same second a request from `172.18.0.1` with `X-Forwarded-For: 2001:db8:1:3::1` signs in with correct credentials
- **THEN** the second request answers 200

#### Scenario: Unresolved addresses share one count
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1`, a request from `172.18.0.1` with `X-Forwarded-For: garbage` fails sign-in, and within the same second a request from `172.18.0.1` with `X-Forwarded-For: other-garbage` signs in with correct credentials
- **THEN** the second request answers 429

#### Scenario: Unresolved addresses do not limit a resolved one
- **WHEN** the server started with `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1`, the unresolved count is limited, and a request from `172.18.0.1` with `X-Forwarded-For: 203.0.113.9` signs in with correct credentials
- **THEN** that request answers 200

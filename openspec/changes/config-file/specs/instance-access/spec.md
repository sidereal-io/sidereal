<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## MODIFIED Requirements

### Requirement: The session cookie is scoped to the browser

The `sidereal_session` cookie SHALL carry the attributes `HttpOnly`, `SameSite=Lax`, `Path=/` and `Max-Age=2592000`. It SHALL carry `Secure` when and only when the request's resolved scheme is HTTPS, as the requirement "The scheme and the client address come from a trusted proxy" defines it. This applies to every `sidereal_session` cookie the server sets: after sign-in, on the refresh of a guarded request, on a cleared stale cookie, and on sign-out.

#### Scenario: Cookie attributes after sign-in
- **WHEN** Sam signs in from a peer that is not a trusted proxy, with no forwarded headers
- **THEN** the `Set-Cookie` header names `sidereal_session`, contains `HttpOnly`, `SameSite=Lax`, `Path=/` and `Max-Age=2592000`, and does not contain `Secure`

#### Scenario: Cookie is Secure behind a trusted proxy
- **WHEN** the server started with `http.trusted_proxies` naming the peer, and Sam signs in with `X-Forwarded-Proto: https`
- **THEN** the `Set-Cookie` header contains `Secure`, along with `HttpOnly`, `SameSite=Lax`, `Path=/` and `Max-Age=2592000`

#### Scenario: Trusted proxy over plain HTTP
- **WHEN** the server started with `http.trusted_proxies` naming the peer, and Sam signs in with `X-Forwarded-Proto: http`
- **THEN** the `Set-Cookie` header does not contain `Secure`

#### Scenario: Sign-out behind a trusted proxy
- **WHEN** the server started with `http.trusted_proxies` naming the peer, and Sam sends `DELETE /api/session` with the cookie from sign-in and `X-Forwarded-Proto: https`
- **THEN** the status is 204 and the cleared `sidereal_session` cookie contains `Secure` and `Max-Age=0`

### Requirement: An allowed origin matches the Host header or the list

An origin SHALL be allowed when its host and port equal the request's `Host` header, or when it is listed in `http.allowed_origins`. Hosts compare case-insensitively. A port of 80 or 443 counts as no port, on both sides. The scheme is not compared against `Host`.

#### Scenario: Same host, default port
- **WHEN** a caller sends `POST /api/session` with correct credentials, once with `Host: photos.example` and `Origin: https://photos.example:443`, and once with `Host: photos.example:443` and `Origin: https://photos.example`
- **THEN** both statuses are 200

#### Scenario: A listed origin
- **WHEN** the server started with `allowed_origins = ["https://photos.example"]` in `[http]` and a caller sends `POST /api/session` with correct credentials, `Host: app:5000` and `Origin: https://photos.example`
- **THEN** the status is 200

### Requirement: Extra allowed origins come from the config file

`http.allowed_origins` is optional. When present, it SHALL be an array of origins in the config file, each `scheme://host` or `scheme://host:port` with a scheme of `http` or `https`, such as `allowed_origins = ["https://photos.example", "http://localhost:5173"]`. When neither the config file nor its override variable `SIDEREAL_HTTP_ALLOWED_ORIGINS` sets it, or the array is empty, there SHALL be no extra origin. A listed port of 80 or 443 SHALL match an `Origin` that omits it.

#### Scenario: Unset
- **WHEN** the server starts with no `allowed_origins` key in `[http]`
- **THEN** it starts, and only same-origin state-changing requests are allowed

#### Scenario: A list
- **WHEN** the server starts with `allowed_origins = ["https://photos.example", "http://localhost:5173"]` in `[http]`
- **THEN** it starts, and a `POST /api/session` with `Origin: http://localhost:5173` and `Host: app:5000` is not refused with 403

### Requirement: A malformed allowed origin stops the server

An item in `http.allowed_origins` with a path, a trailing slash, a wildcard, another scheme, or no host SHALL stop the server at start, before it touches the database. The message SHALL name `http.allowed_origins` and not the item's value.

#### Scenario: A malformed item
- **WHEN** the server starts with `allowed_origins = ["https://photos.example/"]` in `[http]`
- **THEN** it exits with a non-zero status before serving, and stderr names `http.allowed_origins` and does not contain `https://photos.example/`

### Requirement: The recovery command uses the server's database settings and never changes the schema

The command SHALL read `database.url`, `database.startup_timeout_seconds`, `database.migration_timeout_seconds` and the TLS settings from the same config file as the server: `/etc/sidereal/sidereal.toml`, or the file that `--config <path>` names. It SHALL apply the same environment overrides as the server. It SHALL stop with the same errors as the server for a missing or unreadable config file, invalid TOML, an unknown section or key, and a wrong type. It SHALL expand references and check values only for the `database` settings, so a broken `storage.root`, `http.web_root` or `http.trusted_proxies` value, or a reference in one of them that cannot be read, SHALL NOT stop it. It SHALL check that the database holds the current Sidereal schema before it reads the `users` table. It SHALL apply no migration and create no table. When the database is empty or behind, the command SHALL print one line on stderr that names the cause and says to start the server first, and exit 1.

#### Scenario: An empty database
- **WHEN** `database.url` names an empty database that no server has started against, and a script runs the command with valid credentials
- **THEN** the exit status is 1, stderr says to start the server first, and the database still holds no `_sqlx_migrations` table

#### Scenario: Missing configuration
- **WHEN** a script runs the command with a config file that has no `database.url`
- **THEN** the exit status is 1, stderr starts with `missing database configuration` and names `database.url`

#### Scenario: Missing config file
- **WHEN** a script runs `siderealctl --config /nonexistent/sidereal.toml reset-admin-password --password-stdin`, and no file exists at that path
- **THEN** the exit status is non-zero, stderr names `/nonexistent/sidereal.toml`, and the command touches no database

#### Scenario: Unknown key in the config file
- **WHEN** a script runs the command with a config file whose `[database]` section holds a key `uri`
- **THEN** the exit status is non-zero, stderr names `database.uri` and does not contain the key's value, and the command touches no database

#### Scenario: A broken storage setting does not block a password reset
- **GIVEN** a config file whose `database.url` names a claimed Sidereal database, and whose `[storage]` section holds `root = "${file:/run/secrets/absent}"`
- **WHEN** a script runs `siderealctl --config <that file> reset-admin-password --password-stdin` with a valid password on stdin
- **THEN** the exit status is 0, and stderr does not name `/run/secrets/absent`

### Requirement: The recovery command reports other database faults as the server does

For any database fault other than an empty or behind database, such as a database that is not Sidereal's or a rejected login, the command SHALL print the same line the server prints for that fault, and exit 1.

#### Scenario: A database that is not Sidereal's
- **WHEN** `database.url` names a database that holds another application's tables, and a script runs the command with valid credentials
- **THEN** the exit status is 1, stderr starts with `database is not an empty or owned Sidereal database`, and the database is unchanged

#### Scenario: A host that accepts the connection and never answers
- **WHEN** `database.url` names a host that accepts the TCP connection and sends nothing, and a script runs the command
- **THEN** within the startup timeout the exit status is 1 and stderr starts with `database unreachable`, the line the server prints for the same host

### Requirement: The command line is checked before anything runs

`siderealctl --help` and `siderealctl reset-admin-password --help` SHALL print the usage on stdout and exit 0 without reading a config file and without touching the database. The usage SHALL name `--config <path>`. `--config <path>` SHALL be accepted before or after the command. No command, an unknown command, an unknown flag or a flag without its value, `--config` included, SHALL print the usage on stderr and exit 2 without touching the database.

#### Scenario: Help
- **WHEN** a script runs `siderealctl --help` with no file at `/etc/sidereal/sidereal.toml` and no `--config`
- **THEN** the exit status is 0 and stdout names `reset-admin-password`, `--username`, `--password-stdin` and `--config`

#### Scenario: Unknown command
- **WHEN** a script runs `siderealctl rotate-keys`
- **THEN** the exit status is 2 and stderr holds the usage

#### Scenario: Config flag on either side of the command
- **WHEN** a script runs `siderealctl --config <path> reset-admin-password --password-stdin` and then `siderealctl reset-admin-password --password-stdin --config <path>`, each time with a valid password on stdin and `<path>` naming a config file whose `database.url` names a claimed Sidereal database
- **THEN** both exit statuses are 0

### Requirement: Trusted proxies come from the config file

`http.trusted_proxies` is optional. When present, it SHALL be an array of IPv4 or IPv6 addresses and CIDR ranges in the config file, such as `trusted_proxies = ["127.0.0.1", "172.16.0.0/12", "::1", "fd00::/8"]`. When neither the config file nor its override variable `SIDEREAL_HTTP_TRUSTED_PROXIES` sets it, or the array is empty, no peer SHALL be a trusted proxy. A peer is a trusted proxy when its TCP address equals a listed address or lies in a listed range. An item that is not an address or a CIDR range SHALL stop the server at start, before it touches the database. The message SHALL name `http.trusted_proxies` and not the item's value.

#### Scenario: Unset
- **WHEN** the server starts with no `trusted_proxies` key in `[http]`
- **THEN** it starts, and no peer is a trusted proxy

#### Scenario: A list
- **WHEN** the server starts with `trusted_proxies = ["127.0.0.1", "172.16.0.0/12", "::1", "fd00::/8"]` in `[http]`
- **THEN** it starts, and a connection from `127.0.0.1`, from `172.18.0.1` or from `::1` is from a trusted proxy, while one from `192.168.1.20` is not

#### Scenario: A malformed item
- **WHEN** the server starts with `trusted_proxies = ["proxy.example"]` in `[http]`
- **THEN** it exits with a non-zero status before serving, and stderr names `http.trusted_proxies` and does not contain `proxy.example`

### Requirement: The scheme and the client address come from a trusted proxy

For every request, the server SHALL resolve a scheme and a client address.

When the peer is not a trusted proxy, the scheme SHALL be HTTP and the client address SHALL be the peer's address.

When the peer is a trusted proxy, the scheme SHALL be HTTPS when `X-Forwarded-Proto` is exactly `https`, compared without regard to case. Any other value, a list of values, or no header SHALL mean HTTP.

#### Scenario: No proxy
- **WHEN** a request arrives from `192.168.1.20`, which is not a trusted proxy, with no forwarded headers
- **THEN** the scheme is HTTP and the client address is `192.168.1.20`

#### Scenario: Proto that is not https
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.1"]` and a request arrives from `172.18.0.1`, once with `X-Forwarded-Proto: http`, once with `X-Forwarded-Proto: https, http`, and once with no `X-Forwarded-Proto`
- **THEN** the scheme is HTTP each time

#### Scenario: Case of the proto value
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.1"]` and a request arrives from `172.18.0.1` with `X-Forwarded-Proto: HTTPS`
- **THEN** the scheme is HTTPS

### Requirement: A trusted proxy's X-Forwarded-For names the client address

When the peer is a trusted proxy, the server SHALL read `X-Forwarded-For` from its last entry to its first. The first entry that is not a trusted proxy SHALL be the client address. An entry that is not an address SHALL count as not trusted, and so SHALL be the client address. When every entry is a trusted proxy, or the header is absent, the client address SHALL be the peer's address.

#### Scenario: One trusted proxy
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.1"]` and a request arrives from `172.18.0.1` with `X-Forwarded-Proto: https` and `X-Forwarded-For: 203.0.113.9`
- **THEN** the scheme is HTTPS and the client address is `203.0.113.9`

#### Scenario: A spoofed entry behind the proxy
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.1"]` and a request arrives from `172.18.0.1` with `X-Forwarded-For: 10.0.0.1, 203.0.113.9`
- **THEN** the client address is `203.0.113.9`, not `10.0.0.1`

#### Scenario: Two trusted proxies in a chain
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.0/16"]` and a request arrives from `172.18.0.1` with `X-Forwarded-For: 203.0.113.9, 172.18.0.5`
- **THEN** the client address is `203.0.113.9`

#### Scenario: Every entry is trusted
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.0/16"]` and a request arrives from `172.18.0.1` with `X-Forwarded-For: 172.18.0.5`
- **THEN** the client address is `172.18.0.1`

### Requirement: The server reads neither Forwarded nor X-Forwarded-Host

The server SHALL NOT read the `Forwarded` header. The server SHALL NOT read `X-Forwarded-Host`: the origin check compares against `Host` alone.

#### Scenario: A Forwarded header from a trusted proxy
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.1"]` and a request arrives from `172.18.0.1` with `Forwarded: for=203.0.113.9;proto=https` and no `X-Forwarded-For` or `X-Forwarded-Proto` header
- **THEN** the scheme is HTTP and the client address is `172.18.0.1`

#### Scenario: An X-Forwarded-Host from a trusted proxy
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.1"]` and no `http.allowed_origins`, and a request from `172.18.0.1` sends `POST /api/session` with correct credentials, `Host: app:5000`, `X-Forwarded-Host: photos.example` and `Origin: https://photos.example`
- **THEN** the status is 403

### Requirement: Forwarded headers from an untrusted peer are refused

A request on any route, web shell files and health probes included, whose peer is not a trusted proxy and which carries an `X-Forwarded-For` or `X-Forwarded-Proto` header SHALL be answered 400 with the body `{"error":"untrusted proxy: set http.trusted_proxies"}`. The server SHALL do so before the origin check and the session check, without reading the database, and without setting a cookie.

#### Scenario: Forwarded headers with no trusted proxies
- **WHEN** the server started with no `http.trusted_proxies` and a caller sends `POST /api/session` with correct credentials and `X-Forwarded-Proto: https`
- **THEN** the status is 400, the body is `{"error":"untrusted proxy: set http.trusted_proxies"}`, no cookie is set, and the `sessions` table is unchanged

#### Scenario: Forwarded headers from a peer outside the list
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.1"]` and a caller at another address sends `GET /healthz` with `X-Forwarded-For: 203.0.113.9`
- **THEN** the status is 400 and the body is `{"error":"untrusted proxy: set http.trusted_proxies"}`

#### Scenario: Refusal wins over the origin check
- **WHEN** the server started with no `http.trusted_proxies` and a caller sends `POST /api/session` with `Origin: http://evil.example` and `X-Forwarded-Proto: https`
- **THEN** the status is 400, not 403

#### Scenario: No forwarded headers, no refusal
- **WHEN** the server started with no `http.trusted_proxies` and a caller sends `GET /healthz` with no forwarded headers
- **THEN** the status is 200

### Requirement: The untrusted-proxy refusal echoes and logs nothing

The response to a request refused for forwarded headers from an untrusted peer SHALL hold nothing taken from the request. The server SHALL write nothing to its log for such a request.

#### Scenario: A refused request leaves no trace
- **WHEN** the server started with no `http.trusted_proxies` and a caller sends `GET /healthz` with `X-Forwarded-For: 203.0.113.9`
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
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.1"]`, a request from `172.18.0.1` with `X-Forwarded-For: 2001:db8:1:2::1` fails sign-in, and within the same second a request from `172.18.0.1` with `X-Forwarded-For: 2001:db8:1:2::ffff` signs in with correct credentials
- **THEN** the second request answers 429

#### Scenario: Another IPv6 /64 is counted apart
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.1"]`, a request from `172.18.0.1` with `X-Forwarded-For: 2001:db8:1:2::1` fails sign-in, and within the same second a request from `172.18.0.1` with `X-Forwarded-For: 2001:db8:1:3::1` signs in with correct credentials
- **THEN** the second request answers 200

#### Scenario: Unresolved addresses share one count
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.1"]`, a request from `172.18.0.1` with `X-Forwarded-For: garbage` fails sign-in, and within the same second a request from `172.18.0.1` with `X-Forwarded-For: other-garbage` signs in with correct credentials
- **THEN** the second request answers 429

#### Scenario: Unresolved addresses do not limit a resolved one
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.1"]`, the unresolved count is limited, and a request from `172.18.0.1` with `X-Forwarded-For: 203.0.113.9` signs in with correct credentials
- **THEN** that request answers 200

## RENAMED Requirements

- FROM: `### Requirement: Extra allowed origins come from the environment`
- TO: `### Requirement: Extra allowed origins come from the config file`

- FROM: `### Requirement: Trusted proxies come from the environment`
- TO: `### Requirement: Trusted proxies come from the config file`

<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## MODIFIED Requirements

### Requirement: The username and client fields describe who acted

In a `security event:` line, these fields SHALL hold these values:

- `username`: the user the event is about, as the requirement "A failed sign-in names no username" limits it;
- `client_address`: the request's resolved client address, as the requirement "The scheme and the client address come from a trusted proxy" in `instance-access` defines it, left out when it is unresolved;
- `user_agent`: the request's `User-Agent` header, left out when the request has none.

#### Scenario: An unresolved client address
- **WHEN** the server started with `http.trusted_proxies = ["172.18.0.1"]` and a request from `172.18.0.1` with `X-Forwarded-For: garbage` fails sign-in
- **THEN** the new line holds `kind=sign_in` and `outcome=wrong_credentials` and has no `client_address` field

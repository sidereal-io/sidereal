<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## MODIFIED Requirements

### Requirement: The socket carries a heartbeat

While the socket is open, the server SHALL send the text message `{"type":"heartbeat"}` and a WebSocket ping every 30 seconds, after it has checked the session. Apart from the heartbeat, the server SHALL send only the Asset messages that the asset-library and processing-goals capabilities describe, and SHALL send no binary message. When the client has sent nothing for 60 seconds, a pong included, the server SHALL end the connection.

#### Scenario: A heartbeat arrives
- **WHEN** Sam opens the socket and waits
- **THEN** within 35 seconds the client receives the text message `{"type":"heartbeat"}`

#### Scenario: A silent client is dropped
- **WHEN** a client opens the socket and then sends nothing, answers no ping, and keeps its connection open
- **THEN** the server ends the connection within 70 seconds of the upgrade

#### Scenario: A client that answers pings stays
- **WHEN** a client opens the socket and answers every ping with a pong, but sends no other message, for 90 seconds
- **THEN** the socket is still open

#### Scenario: An idle library sends only heartbeats
- **WHEN** Sam opens the socket, and no upload and no goal change happens for 70 seconds
- **THEN** every text message the client receives is `{"type":"heartbeat"}`, and it receives no binary message

## ADDED Requirements

### Requirement: A socket that misses an Asset message closes with 1011

When the server cannot give an open socket every Asset message in order, it SHALL close that socket with code 1011, so the page reconnects and loads the library again. This SHALL happen in two cases:

- the server cannot read the Asset's entry from PostgreSQL to build a message: it SHALL close every open socket;
- one socket falls more than 256 messages behind the messages the server has to send it: it SHALL close that socket only.

The server SHALL log one line for each message it could not build, naming the Asset's id.

#### Scenario: The entry cannot be read
- **WHEN** Sam has the socket open, a goal changes state, and PostgreSQL refuses the read of that Asset's entry
- **THEN** the server closes the socket with code 1011, and the server log gains a line that names the Asset's id

#### Scenario: A socket that falls behind
- **WHEN** one client has the socket open and reads nothing from it while the server has more than 256 Asset messages to send it, and a second client reads every message
- **THEN** the server closes the first client's socket with code 1011, and the second client's socket stays open

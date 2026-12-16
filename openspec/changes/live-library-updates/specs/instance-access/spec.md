<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## MODIFIED Requirements

### Requirement: The open socket closes when its session is gone

While the socket is open, the server SHALL check its session every 30 seconds, on each text or binary client message, and before each Asset message, which it SHALL send only to a live session. When the session's row is gone or has expired, it SHALL close the socket with code 1008. After a deletion, the next check SHALL start within 30 seconds, and the close within 35 seconds: 1008, or 1011 when PostgreSQL does not answer. It SHALL ignore what a client message says and send no reply.

#### Scenario: A session revoked mid-connection
- **WHEN** Sam opens the socket, the session row is deleted from the `sessions` table, and Sam sends any text message
- **THEN** the server closes the socket with code 1008

#### Scenario: A session expired mid-connection
- **WHEN** Sam opens the socket, the session row's expiry is set to one minute in the past, and Sam sends any text message
- **THEN** the server closes the socket with code 1008

#### Scenario: Revocation with a silent client
- **WHEN** Sam opens the socket, sends nothing, and the session row is deleted from the `sessions` table
- **THEN** the server closes the socket with code 1008 within 35 seconds of the deletion

#### Scenario: Access recovery ends the socket
- **WHEN** Sam has the socket open and an operator runs `siderealctl reset-admin-password`
- **THEN** the server closes the socket with code 1008 within 35 seconds

#### Scenario: Revocation while PostgreSQL stalls
- **WHEN** Sam opens the socket and sends nothing, the session row is deleted from the `sessions` table, and another transaction then holds a lock that blocks every read of the `sessions` table
- **THEN** the server closes the socket with code 1011 within 35 seconds of the deletion

#### Scenario: A live session keeps its socket
- **WHEN** Sam opens the socket and sends a text message
- **THEN** the socket stays open and the server sends no reply

#### Scenario: A revoked session gets no Asset message
- **WHEN** Sam opens the socket, sends nothing, the session row is deleted from the `sessions` table, and Nova then uploads `nebula.png` through another session before the next heartbeat
- **THEN** the server closes the socket with code 1008 before the next heartbeat, and no message the client receives before the close is an Asset message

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

### Requirement: The socket subscribes to Asset messages before its 101

The server SHALL subscribe a socket to Asset messages before it answers the upgrade with 101. While the socket's task keeps up, each Asset message sent after the 101 SHALL reach the task in order, even before the task first runs. The task SHALL send each one after its session check, or close the socket as "The open socket closes when its session is gone" says or, when it falls behind, as the 1011 requirement says. So a list loaded after the socket opens misses no later change.

#### Scenario: A message sent at once after the 101
- **WHEN** Sam's client receives the 101 for the socket, and the server sends an Asset message at once, before the socket's task has run
- **THEN** the client receives that Asset message

### Requirement: A socket that misses an Asset message closes with 1011

When the server cannot give an open socket every Asset message in order, it SHALL close it with code 1011 once it has sent the earlier messages, or end the connection if the close frame takes over 5 seconds, so the page reloads. When a read of an Asset's entry for a message fails or is not done 5 seconds after it was asked for, it SHALL close every open socket and log one line naming the Asset's id. When one socket's task falls over 256 messages behind, it SHALL close that socket only.

#### Scenario: The entry cannot be read
- **WHEN** Sam has two sockets open, and the server cannot build an Asset message because its read of the Asset's entry fails
- **THEN** the server closes both sockets with code 1011

#### Scenario: A failed read is logged once
- **WHEN** the server's read of an Asset's entry for a message fails
- **THEN** the server log gains exactly one line that names the Asset's id

#### Scenario: A read that does not finish
- **WHEN** Sam has two sockets open whose clients read and that have no earlier Asset message still to send, another transaction holds a lock that blocks every read of the `assets` table, and the server is asked for Asset messages for two Assets
- **THEN** each request returns at once, both clients receive a close with code 1011 within 10 seconds of the first request, and the log gains exactly one line, which names the first Asset's id

#### Scenario: A socket that falls behind
- **WHEN** Sam has two sockets open, the server sends 300 Asset messages in a row, the first socket sends each one to its client before the next is sent, and the second socket's task does not run until all 300 are sent
- **THEN** the server closes the second socket with code 1011
- **AND** the first socket stays open and receives the next Asset message

### Requirement: A wait the client or database cannot finish ends the socket

The server SHALL hold each session check to the earlier of the silence deadline and 5 seconds after the check starts. A check still waiting then SHALL close the socket with code 1011. The server SHALL hold each send on the socket to the earlier of the silence deadline and the next 30-second session check. A send still waiting then SHALL end the connection with no close frame. So no wait holds off the 30-second check. The page then reconnects and loads the library again.

#### Scenario: A client that reads nothing
- **WHEN** Sam's client sends nothing and reads nothing, its session stays live, and the server sends it fewer than 256 Asset messages, each large enough that the connection cannot carry them all before the next session check
- **THEN** the server ends the connection by that check with no close frame: when the client reads again, it receives Asset messages and then the end of the connection, and no close frame

#### Scenario: A session check that stalls
- **WHEN** Sam's client reads, another transaction holds a lock that blocks every read of the `sessions` table, and the server is to send an Asset message
- **THEN** the server closes the socket with code 1011 within 10 seconds

#### Scenario: Revocation while a send waits
- **WHEN** Sam's client sends nothing and reads nothing, the server sends it Asset messages until a send waits, and the session row is then deleted from the `sessions` table
- **THEN** the server ends the connection within 30 seconds of the deletion: when the client reads again, it receives Asset messages and then the end of the connection, and no close frame

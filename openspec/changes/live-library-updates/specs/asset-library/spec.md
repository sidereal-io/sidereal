<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## ADDED Requirements

### Requirement: An Asset message carries the Asset's list entry

An Asset message SHALL be the text message `{"type":"asset","asset":{…}}` on the events socket. Its `asset` object SHALL hold the same fields, with the same meanings, as the Asset's entry in `GET /api/assets`: `id`, `kind`, `name`, `current_version_id`, `original_url`, `preview_url` and `processing`. It SHALL hold the entry as PostgreSQL holds it when the server reads it for the message. A message SHALL be about an original only, never about a derived Asset.

#### Scenario: A message holds the list's fields
- **WHEN** Sam has the socket open, and Nova uploads `nebula.png`
- **THEN** the socket receives a message whose `type` is `asset` and whose `asset` holds exactly the fields `id`, `kind`, `name`, `current_version_id`, `original_url`, `preview_url` and `processing`, with `name` `nebula.png`

#### Scenario: No message names a preview
- **WHEN** Sam has the socket open, and Nova uploads `m42.tif`, whose preview run succeeds
- **THEN** every Asset message the socket receives has the `id` of `m42.tif`, and none has the id of its preview

### Requirement: Every open socket gets each Asset message in read order

The server SHALL send each Asset message to every open events socket, in the order in which it read the messages' entries from PostgreSQL.

#### Scenario: Two sockets get the same message
- **WHEN** Sam has two sockets open, and Nova uploads `nebula.png`
- **THEN** each socket receives an Asset message whose `asset.name` is `nebula.png`

#### Scenario: The last message matches the list
- **WHEN** Sam has the socket open, Nova uploads `nebula.png`, its goal ends `satisfied`, and Sam then lists the library
- **THEN** the last message the socket received for that Asset has an `asset` equal to the list's entry for `nebula.png`, with `processing` `satisfied` and `preview_url` `/api/assets/<id>/preview`

### Requirement: A new original is announced on the events socket

When a first upload commits a new original and its goal, the server SHALL send that Asset's message, even when the client that sent the upload goes away before the answer. A repeat upload answered 409, a refused upload and an upload that fails SHALL send no message of their own.

#### Scenario: A first upload
- **WHEN** Sam has the socket open, and Nova uploads `nebula.png` to an empty library and the server answers 201
- **THEN** the socket receives an Asset message whose `asset.name` is `nebula.png` and whose `asset.id` is the 201 body's `asset.id`

#### Scenario: The client that uploads goes away
- **WHEN** Sam has the socket open on one connection, the `assets` table is locked, a second connection sends Nova's upload of `nebula.png`, and that connection closes while the upload's insert waits on the lock, after which the lock is released
- **THEN** within 5 seconds the socket receives an Asset message whose `asset.name` is `nebula.png` and whose `asset.processing` is `pending`, which only the upload sends

#### Scenario: A repeat upload
- **WHEN** Nova uploads `nebula.png`, its goal ends `satisfied`, Sam then opens the socket, and Nova uploads the same bytes again and the server answers 409
- **THEN** the socket receives no Asset message within 2 seconds of the answer

#### Scenario: A refused upload
- **WHEN** Sam has the socket open, and Nova uploads a text file and the server answers 415
- **THEN** the socket receives no Asset message within 2 seconds of the answer

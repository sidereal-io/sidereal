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

The server SHALL send each Asset message to every open events socket, in the order in which it read the messages' entries from PostgreSQL. It SHALL read each entry after the change that the message announces has committed. Neither the upload's answer nor the worker SHALL wait for that read or that send. A socket sends each message only after its session check, and closes when it misses one, as the instance-access capability says.

#### Scenario: Two sockets get the same message
- **WHEN** Sam has two sockets open, and Nova uploads `nebula.png`
- **THEN** each socket receives an Asset message whose `asset.name` is `nebula.png`

#### Scenario: The last message matches the list
- **WHEN** Sam has the socket open, Nova uploads `nebula.png`, the socket receives within 5 seconds an Asset message for it with `processing` `satisfied`, and Sam then lists the library
- **THEN** the last message the socket received for that Asset has an `asset` equal to the list's entry for `nebula.png`, with `processing` `satisfied` and `preview_url` `/api/assets/<id>/preview`

### Requirement: A new original is announced on the events socket

When ingest reports that a first upload committed a new original and its goal, the server SHALL send that Asset's message, even when the client that sent the upload goes away before the answer. A repeat upload answered 409, a refused upload and an upload that ends in an error SHALL send no message of their own, even when the error came after the commit landed. Such an Asset appears with the worker's `running` message, when the worker claims its goal, or with the next list load.

#### Scenario: A first upload
- **WHEN** Sam has the socket open, and Nova uploads `nebula.png` to an empty library and the server answers 201
- **THEN** the socket receives an Asset message whose `asset.name` is `nebula.png` and whose `asset.id` is the 201 body's `asset.id`

#### Scenario: The client that uploads goes away
- **WHEN** Sam has the socket open, the worker is busy with another Asset's goal and stays busy until the test releases it, the `assets` table is locked in a mode that allows reads and blocks inserts, Nova's upload of `nebula.png` is sent, and its request is cancelled while the upload's insert waits on the lock, after which the lock is released
- **THEN** within 5 seconds the socket receives an Asset message whose `asset.name` is `nebula.png` and whose `asset.processing` is `pending`, which only the upload sends, because the busy worker cannot yet claim that goal

#### Scenario: A repeat upload
- **WHEN** Sam has the socket open, a host's goal names first a test Operator that does not end until the test releases it, the worker is busy with the goal of `m31.jpg`, Nova uploads `nebula.png` and the server answers 201, the socket receives an Asset message for `nebula.png` with `processing` `pending`, the test then releases the Operator for `m31.jpg`, the socket receives a message for `nebula.png` with `processing` `running`, the test then releases the Operator for `nebula.png`, the socket receives a message for `nebula.png` with `processing` `satisfied`, and Nova then uploads the same bytes of `nebula.png` again and the server answers 409
- **THEN** the socket receives no Asset message within 2 seconds of the answer

#### Scenario: A refused upload
- **WHEN** Sam has the socket open, and Nova uploads a text file and the server answers 415
- **THEN** the socket receives no Asset message within 2 seconds of the answer

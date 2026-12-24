# asset-library Specification

## Purpose
Let Nova find uploaded images by stable identity and retrieve their original
bytes after the server restarts. Assets and Asset versions use the shared glossary.

## Requirements

### Requirement: An accepted image has a durable Asset and immutable version

A successful first upload SHALL persist an original Asset with an opaque id,
kind, display name and current-version reference, and an Asset version with
its own opaque id, BLAKE3 content hash, byte size, recognized format and
Source provenance. Core SHALL mint identities and compute hashes. The content
hash SHALL NOT be the primary identity or a unique constraint on versions.
Persisted version bytes and their descriptive record SHALL be immutable.

#### Scenario: A first image enters the library
- **WHEN** Nova successfully uploads a PNG named `nebula.png` to an empty library
- **THEN** one original Asset named `nebula.png` points to one persisted version
- **AND** its hash and size describe the original bytes, its format is PNG, and its provenance identifies the manual-upload Source
- **AND** neither opaque id is derived from the filename or content hash

#### Scenario: Restart preserves identity and content
- **WHEN** the server restarts with the same database and paired storage after a successful upload
- **THEN** the same original Asset id, name, current-version id, version hash, size, format and provenance remain available
- **AND** retrieving its original returns the exact uploaded bytes
- **AND** its preview and the preview's lineage remain

### Requirement: The administrator can list library Assets

`GET /api/assets` SHALL return 200 with a JSON `assets` array of committed
originals. Each entry SHALL include `id`, `kind`, `name`,
`current_version_id`, `media_type`, `original_url`, `preview_url` and
`processing`. The `preview_url` SHALL be `/api/assets/<id>/preview` when
the current version has a preview, and `null` otherwise. The list SHALL NOT include a derived Asset, a staging file or an unreferenced
stored object. A database failure SHALL return 503, not an empty library.

#### Scenario: Empty library
- **WHEN** a signed-in administrator lists a library with no Assets
- **THEN** the response is 200 with `{"assets":[]}`

#### Scenario: List after upload
- **WHEN** Nova lists the library after uploading `nebula.jpg`, whose goal is `satisfied`
- **THEN** the response includes its persisted name and identities, the `media_type` `image/jpeg`, a URL for its original bytes, a URL for its preview and `processing` `satisfied`

#### Scenario: The list holds originals only
- **WHEN** Nova lists the library after uploading `nebula.png` and `m42.tif`, whose preview runs both succeeded
- **THEN** the `assets` array holds exactly two entries, `nebula.png` and `m42.tif`, and no entry for either preview

#### Scenario: An Asset with no preview
- **WHEN** Nova lists the library, which holds `m31.png`, saved before this change, whose goal is `pending`
- **THEN** the entry for `m31.png` has `preview_url` `null` and `processing` `pending`

#### Scenario: An Asset whose goal needs attention
- **WHEN** Nova lists the library, which holds `cmyk.tif`, whose preview run failed
- **THEN** the entry for `cmyk.tif` has `preview_url` `null` and `processing` `needs_attention`, and holds no message

#### Scenario: Database unavailable
- **WHEN** a list request passes the session check but PostgreSQL becomes unavailable before the library query
- **THEN** the response is 503 and does not claim the library is empty

### Requirement: Original retrieval returns stored bytes

`GET /api/assets/{id}/original` SHALL return status 200, the recognized
media type and the bytes stored at the current version's hash path. While the
object is intact, these are the exact uploaded bytes. Retrieval SHALL NOT
re-hash them; finding a damaged or replaced object is left to a later
verify-and-repair feature. Unknown Asset ids, and the ids of derived Assets,
SHALL return 404.

#### Scenario: Original is a JPEG despite its filename
- **WHEN** Nova retrieves an accepted JPEG whose name ends in `.png`
- **THEN** the response body is the uploaded bytes and its Content-Type is `image/jpeg`

#### Scenario: Original of a TIFF
- **WHEN** Nova retrieves the original of an accepted TIFF named `m42.tif`
- **THEN** the response body is the uploaded bytes and its Content-Type is `image/tiff`

#### Scenario: Unknown Asset
- **WHEN** an administrator requests an original for an id not in the library
- **THEN** the response is 404 and contains no file bytes

#### Scenario: A derived Asset's id
- **WHEN** an administrator requests the original for the id of a preview
- **THEN** the response is 404 and contains no file bytes

### Requirement: A failed original read never looks complete

When storage is unavailable, or the object is missing, cannot be opened or is
not a regular file, retrieval SHALL find this before the response starts,
return a clear 503 and leave the Asset and its version unchanged. When a read
fails after the response has started, the server SHALL abort the response
before its end, so that the client never receives a complete body, and SHALL
log the failure.

#### Scenario: Original is missing
- **WHEN** an Asset exists but its original object is missing, cannot be opened or is not a regular file
- **THEN** original retrieval returns 503 and the Asset and version remain unchanged

#### Scenario: Read fails during the transfer
- **WHEN** reading an original fails after some of its bytes have been sent
- **THEN** the client sees a failed transfer, not a complete 200 body
- **AND** the Asset and version remain unchanged

### Requirement: Original responses are private and never sniffed

Every original response that carries file bytes (status 200) SHALL send
`X-Content-Type-Options: nosniff` and `Cache-Control: no-store`. The session
guard's 401 responses carry no file bytes and keep their existing headers.

#### Scenario: Original response headers
- **WHEN** Nova retrieves the original of an accepted PNG
- **THEN** the response has Content-Type `image/png`, `X-Content-Type-Options: nosniff` and `Cache-Control: no-store`

### Requirement: All library data requires an administrator session

Upload, library listing, reading one Asset, original retrieval and preview
retrieval SHALL use the existing administrator session guard, including its
expiry, revocation and refresh behavior. Upload SHALL also use the existing
allowed-origin check. Neither an original, a preview nor library metadata
SHALL be served through the public web-file fallback.

#### Scenario: No valid session
- **WHEN** a caller with an absent, expired or revoked session requests any Asset endpoint
- **THEN** the response is 401 and contains no library metadata, original bytes or preview bytes
- **AND** an upload creates no Asset and publishes no object

#### Scenario: Forbidden origin
- **WHEN** a signed-in administrator submits an upload from an origin the existing origin check refuses
- **THEN** the response is 403 and the library and object store are unchanged

### Requirement: The administrator can read one Asset

`GET /api/assets/{id}` SHALL return 200 with a JSON body of the form
`{"asset": {…}}`. The `asset` object SHALL hold the same fields as a
library list entry, `media_type` included, plus a `facets` array and a
`processing_messages` array. A library list entry and the upload response
SHALL NOT hold `facets` or `processing_messages`. An id that no Asset has,
the id of a derived Asset, or an id that is not well formed SHALL return
404. A database failure SHALL return 503.

#### Scenario: The body wraps the Asset
- **WHEN** a signed-in administrator reads the Asset of `nebula.png`, whose goal is `satisfied`
- **THEN** the response is 200, its body has one field, `asset`, and `asset` holds the `id`, `kind`, `name`, `current_version_id`, `media_type`, `original_url`, `preview_url` and `processing` that the library list gives for that Asset, with the `media_type` `image/png`, a `facets` array, and `processing_messages` `[]`

#### Scenario: A JPEG's media type
- **WHEN** a signed-in administrator reads the Asset of `nebula.jpg`
- **THEN** the response is 200 and its `asset.media_type` is `image/jpeg`

#### Scenario: A TIFF's media type
- **WHEN** a signed-in administrator reads the Asset of `m42.tif`, a TIFF
- **THEN** the response is 200 and its `asset.media_type` is `image/tiff`, not the preview's `image/jpeg`

#### Scenario: A frame's media type
- **WHEN** a signed-in administrator reads the Asset of `m42.fits`, the sample frame
- **THEN** the response is 200 and its `asset.media_type` is `image/fits`

#### Scenario: The bytes decide the media type, not the name
- **WHEN** a signed-in administrator reads the Asset of a file named `m31.jpg` that holds PNG bytes
- **THEN** the response is 200 and its `asset.media_type` is `image/png`

#### Scenario: The list and the upload keep their shape
- **WHEN** a signed-in administrator uploads `nebula.png` and then lists the library
- **THEN** the 201 body's `asset` and the library list entry for that Asset each hold the `media_type` `image/png`
- **AND** neither holds `facets` or `processing_messages`

#### Scenario: A repeat upload's answer carries the media type
- **WHEN** a signed-in administrator uploads the bytes of `nebula.png` a second time, and the server answers 409
- **THEN** the 409 body's `asset` holds the `media_type` `image/png`

#### Scenario: Unknown or malformed id
- **WHEN** a signed-in administrator reads an id that no Asset has, or the id `not-an-id`
- **THEN** the response is 404 and contains no library data

#### Scenario: A derived Asset's id
- **WHEN** a signed-in administrator reads the id of a preview
- **THEN** the response is 404 and contains no library data

#### Scenario: Database unavailable
- **WHEN** a read passes the session check but PostgreSQL becomes unavailable before the query
- **THEN** the response is 503 and does not claim the Asset is missing or has no facets

### Requirement: Reading an Asset returns its facets without provenance

The `facets` array SHALL hold one entry for each facet value of the Asset
and of its current version, ordered by facet name. Each entry SHALL hold
`name`, `label`, `type`, `value` and `unit`, with the label, type and unit
taken from the schema version the value was written under. An Asset with
no facet values SHALL have an empty `facets` array. The response SHALL NOT
include provenance.

#### Scenario: An Asset with its file size
- **WHEN** a signed-in administrator reads the Asset of `nebula.png`, uploaded before this change, with 1,234,567 bytes, whose file-size run succeeded
- **THEN** the response is 200 and its `asset.facets` is `[{"name":"image.file-size","label":"File size","type":"count","value":1234567,"unit":"bytes"}]`

#### Scenario: An Asset with its file size and dimensions
- **WHEN** a signed-in administrator reads the Asset of `nebula.png`, uploaded after this change, a PNG of 1,234,567 bytes and 4,096 by 2,160 pixels, whose file-size and header runs succeeded
- **THEN** the response is 200 and its `asset.facets` is `[{"name":"image.file-size","label":"File size","type":"count","value":1234567,"unit":"bytes"},{"name":"image.height","label":"Height","type":"count","value":2160,"unit":"pixels"},{"name":"image.width","label":"Width","type":"count","value":4096,"unit":"pixels"}]`

#### Scenario: An Asset whose header run failed
- **WHEN** a signed-in administrator reads the Asset of a PNG of 1,000 bytes, uploaded after this change, whose file-size run succeeded and whose header run failed
- **THEN** the response is 200 and its `asset.facets` is `[{"name":"image.file-size","label":"File size","type":"count","value":1000,"unit":"bytes"}]`

#### Scenario: An Asset with no facets
- **WHEN** a signed-in administrator reads an Asset that has no facet values
- **THEN** the response is 200 and its `asset.facets` is `[]`

### Requirement: An upload of bytes already in the library finds the existing Asset

When the Source accepts an upload whose BLAKE3 content hash equals the hash of
any version of an existing original, and publication stores the bytes or
reuses a stored object that passes its check, ingest SHALL find that original
and commit no new Asset or version. This holds whichever Source brought the
existing version in. When publication fails, the upload SHALL fail as managed storage says, and find no
Asset. An upload the Source refuses SHALL be refused as before, whatever its
hash.

#### Scenario: Different bytes make a new Asset
- **WHEN** the library holds `nebula.png`, and Nova uploads `nebula.jpg`, whose bytes differ
- **THEN** the library holds two Assets

#### Scenario: Another Source brought the bytes in
- **WHEN** the library holds an Asset whose version has the upload's hash and another Source's provenance, and the Source accepts the upload
- **THEN** the upload finds that Asset
- **AND** its version keeps the other Source's provenance, and no new Asset or version exists

#### Scenario: The Source refuses bytes already in the library
- **WHEN** the library holds an Asset whose version has the upload's hash, and the Source refuses the upload
- **THEN** the upload is refused
- **AND** the Assets and versions are unchanged

### Requirement: The found Asset stays as it is

The Asset an upload finds SHALL keep its name, kind, current version and
provenance. Ingest SHALL NOT store the upload's filename anywhere.

#### Scenario: The same bytes under another name
- **WHEN** the library holds one Asset named `nebula.png`, and Nova uploads the same bytes as `m31-final.png`
- **THEN** the library still holds exactly one Asset and one Asset version
- **AND** that Asset is still named `nebula.png`, with the same id, current-version id and provenance as before

### Requirement: An upload finds the oldest of several matching Assets

When versions of several originals have the upload's hash, ingest SHALL find
the original whose matching version was ingested first, and, among versions
ingested at the same moment, the original with the lowest id. All those
Assets SHALL stay as they are.

#### Scenario: Two Assets already share the bytes
- **WHEN** a database built before this change holds two Assets whose versions have the same hash, and Nova uploads those bytes again
- **THEN** the upload finds the Asset whose version was ingested first
- **AND** both Assets and their versions are unchanged, and no third Asset exists

### Requirement: Concurrent uploads of the same bytes make one Asset

When two or more uploads of the same bytes, none already in the library,
reach the Asset commit at the same time, exactly one SHALL commit a new Asset.
Every other one SHALL find that Asset, as an upload of bytes already in the
library does.

#### Scenario: Two uploads at the same moment
- **WHEN** two uploads of the same new bytes, named `a.png` and `b.png`, reach the Asset commit together
- **THEN** the library holds exactly one Asset and one Asset version for those bytes
- **AND** one upload reports a new Asset and the other reports that same Asset as found

### Requirement: An upload never finds a derived Asset

The check for a repeat upload SHALL NOT match a derived Asset's version. An
upload whose bytes equal only a preview's SHALL make a new original.

#### Scenario: The bytes of a preview
- **WHEN** the library holds `m42.tif` and its preview, and Nova uploads the preview's bytes as `m42-preview.jpg`
- **THEN** the answer is 201, and the library lists `m42.tif` and a new original named `m42-preview.jpg`
- **AND** the new original's version shares the stored object of the preview's version

### Requirement: Preview retrieval returns the preview's bytes

`GET /api/assets/{id}/preview` SHALL return status 200, the preview's media
type and the bytes stored for the preview of the Asset's current version.
Retrieval SHALL NOT re-hash them. It SHALL return 404 for an unknown or
malformed id, for the id of a derived Asset, and for an original whose
current version has no preview.

#### Scenario: The preview of a TIFF
- **WHEN** Nova retrieves the preview of `m42.tif`, whose preview run succeeded
- **THEN** the response is 200 with Content-Type `image/jpeg`, and its body is the bytes the preview run wrote

#### Scenario: An original with no preview
- **WHEN** Nova retrieves the preview of `m31.png`, saved before this change
- **THEN** the response is 404 and contains no file bytes

#### Scenario: Unknown or derived id
- **WHEN** an administrator retrieves the preview for an id not in the library, or for the id of a preview
- **THEN** the response is 404 and contains no file bytes

### Requirement: A failed preview read never looks complete

When storage is unavailable, or the preview's object is missing, cannot be
opened or is not a regular file, preview retrieval SHALL find this before
the response starts, return a clear 503 and leave every Asset and version
unchanged. When a read fails after the response has started, the server
SHALL abort the response before its end, so that the client never receives
a complete body, and SHALL log the failure.

#### Scenario: The preview's object is missing
- **WHEN** an original has a preview whose stored object is missing
- **THEN** preview retrieval returns 503, and the original, the preview and their versions remain unchanged

#### Scenario: Read fails during the transfer
- **WHEN** reading a preview fails after some of its bytes have been sent
- **THEN** the client sees a failed transfer, not a complete 200 body

### Requirement: Preview responses are private and never sniffed

Every preview response that carries file bytes (status 200) SHALL send
`X-Content-Type-Options: nosniff` and `Cache-Control: no-store`.

#### Scenario: Preview response headers
- **WHEN** Nova retrieves the preview of an accepted TIFF
- **THEN** the response has Content-Type `image/jpeg`, `X-Content-Type-Options: nosniff` and `Cache-Control: no-store`

### Requirement: An Asset's answer carries its processing state

The `processing` field of a library list entry, an upload answer and an
Asset read SHALL be the state of the current version's processing goal:
`pending`, `running`, `blocked`, `satisfied` or `needs_attention`. An Asset
read's `processing_messages` SHALL hold that goal's messages, in order, as
text: one for each run that failed when the goal is `needs_attention`, and
none in any other state.

#### Scenario: A goal that needs attention
- **WHEN** a signed-in administrator reads the Asset of `cmyk.tif`, whose preview run failed with the reason `the TIFF image type is not supported`
- **THEN** the response is 200, its `asset.processing` is `needs_attention` and its `asset.processing_messages` is `["the TIFF image type is not supported"]`

### Requirement: An Asset message carries the Asset's list entry

An Asset message SHALL be the text message `{"type":"asset","asset":{…}}` on the events socket. Its `asset` object SHALL hold the same fields, with the same meanings, as the Asset's entry in `GET /api/assets`: `id`, `kind`, `name`, `current_version_id`, `media_type`, `original_url`, `preview_url` and `processing`. It SHALL hold the entry as PostgreSQL holds it when the server reads it for the message. A message SHALL be about an original only, never about a derived Asset.

#### Scenario: A message holds the list's fields
- **WHEN** Sam has the socket open, and Nova uploads `nebula.png`
- **THEN** the socket receives a message whose `type` is `asset` and whose `asset` holds exactly the fields `id`, `kind`, `name`, `current_version_id`, `media_type`, `original_url`, `preview_url` and `processing`, with `name` `nebula.png` and `media_type` `image/png`

#### Scenario: A frame's message
- **WHEN** Sam has the socket open, and Nova uploads the sample frame as `m42.fits`
- **THEN** the socket receives an Asset message whose `asset.name` is `m42.fits` and whose `asset.media_type` is `image/fits`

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

### Requirement: A list entry carries its current version's media type

The `media_type` of a list entry, an upload answer and an Asset message
SHALL be the media type of the Asset's current version, as its Source
recognised it from the bytes.

#### Scenario: A frame in the list
- **WHEN** Nova lists the library after uploading the sample frame as `m42.fits`, whose goal is `satisfied`
- **THEN** the entry for `m42.fits` has the `media_type` `image/fits`, `preview_url` `null` and `processing` `satisfied`

### Requirement: A facet entry names its value type

The `type` of each entry in an Asset's `facets` array SHALL be `count`,
`decimal`, `text` or `timestamp`. A count's `value` SHALL be a JSON whole
number. A decimal's `value` SHALL be a JSON number that reads back as the
value core stored. A text's `value` SHALL be a JSON string that holds
exactly the text core stored. A timestamp's `value` SHALL be a JSON string
of the form `YYYY-MM-DDThh:mm:ss.sssZ`: RFC 3339 text in UTC, with exactly
three digits of fraction and a `Z` at the end.

#### Scenario: An Asset with a decimal facet
- **WHEN** a signed-in administrator reads the Asset of a frame whose `astro.fits.sensor-temperature` value is -9.899999618530273
- **THEN** the response is 200 and its `asset.facets` holds `{"name":"astro.fits.sensor-temperature","label":"Sensor temperature","type":"decimal","value":-9.899999618530273,"unit":"°C"}`

#### Scenario: A decimal with no fraction
- **WHEN** a signed-in administrator reads the Asset of a frame whose `astro.fits.exposure-time` value is 300
- **THEN** its entry for `astro.fits.exposure-time` has the `type` `decimal` and a `value` that a JSON reader reads as the number 300

#### Scenario: An Asset with a text facet
- **WHEN** a signed-in administrator reads the Asset of a frame whose `astro.fits.filter` value is `Ha`
- **THEN** the response is 200 and its `asset.facets` holds `{"name":"astro.fits.filter","label":"Filter","type":"text","value":"Ha","unit":""}`

#### Scenario: Text with quotes and markup
- **WHEN** a signed-in administrator reads the Asset of a frame whose `astro.fits.object` value is `O'Brien "M 31" <b>`
- **THEN** its entry for `astro.fits.object` has the `type` `text` and a `value` that a JSON reader reads as exactly `O'Brien "M 31" <b>`

#### Scenario: An Asset with a timestamp facet
- **WHEN** a signed-in administrator reads the Asset of a frame whose `astro.fits.capture-time` value is 2026-12-19 21:04:33.120 UTC
- **THEN** the response is 200 and its `asset.facets` holds `{"name":"astro.fits.capture-time","label":"Capture time","type":"timestamp","value":"2026-12-19T21:04:33.120Z","unit":""}`

#### Scenario: A timestamp on a whole second and in an early year
- **WHEN** a signed-in administrator reads Assets whose `astro.fits.capture-time` values are, in turn, 2026-12-19 21:04:33.000 UTC and 0001-01-01 00:00:00.000 UTC
- **THEN** their `astro.fits.capture-time` values are, in turn, `"2026-12-19T21:04:33.000Z"` and `"0001-01-01T00:00:00.000Z"`

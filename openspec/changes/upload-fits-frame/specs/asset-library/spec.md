## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: A list entry carries its current version's media type

The `media_type` of a list entry, an upload answer and an Asset message
SHALL be the media type of the Asset's current version, as its Source
recognised it from the bytes.

#### Scenario: A frame in the list
- **WHEN** Nova lists the library after uploading the sample frame as `m42.fits`, whose goal is `satisfied`
- **THEN** the entry for `m42.fits` has the `media_type` `image/fits`, `preview_url` `null` and `processing` `satisfied`

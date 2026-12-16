## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: The administrator can list library Assets

`GET /api/assets` SHALL return 200 with a JSON `assets` array of committed
originals. Each entry SHALL include `id`, `kind`, `name`,
`current_version_id`, `original_url`, `preview_url` and `processing`. The
`preview_url` SHALL be `/api/assets/<id>/preview` when the Asset's current
version has a preview, and `null` when it has none. The list SHALL NOT
include a derived Asset, a staging file or an unreferenced stored object. A
database failure SHALL return 503, not an empty library.

#### Scenario: Empty library
- **WHEN** a signed-in administrator lists a library with no Assets
- **THEN** the response is 200 with `{"assets":[]}`

#### Scenario: List after upload
- **WHEN** Nova lists the library after uploading `nebula.jpg`, whose goal is `satisfied`
- **THEN** the response includes its persisted name and identities, a URL for its original bytes, a URL for its preview and `processing` `satisfied`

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
library list entry, plus `media_type` (that of its current
version), a `facets` array and a `processing_messages` array. A
library list entry and the upload response SHALL NOT hold
`media_type` or `processing_messages`. An id that no Asset has, the id of a
derived Asset, or an id that is not well formed SHALL return 404. A
database failure SHALL return 503.

#### Scenario: The body wraps the Asset
- **WHEN** a signed-in administrator reads the Asset of `nebula.png`, whose goal is `satisfied`
- **THEN** the response is 200, its body has one field, `asset`, and `asset` holds the `id`, `kind`, `name`, `current_version_id`, `original_url`, `preview_url` and `processing` that the library list gives for that Asset, the `media_type` `image/png`, a `facets` array, and `processing_messages` `[]`

#### Scenario: A JPEG's media type
- **WHEN** a signed-in administrator reads the Asset of `nebula.jpg`
- **THEN** the response is 200 and its `asset.media_type` is `image/jpeg`

#### Scenario: A TIFF's media type
- **WHEN** a signed-in administrator reads the Asset of `m42.tif`, a TIFF
- **THEN** the response is 200 and its `asset.media_type` is `image/tiff`, not the preview's `image/jpeg`

#### Scenario: The bytes decide the media type, not the name
- **WHEN** a signed-in administrator reads the Asset of a file named `m31.jpg` that holds PNG bytes
- **THEN** the response is 200 and its `asset.media_type` is `image/png`

#### Scenario: The list and the upload keep their shape
- **WHEN** a signed-in administrator uploads `nebula.png` and then lists the library
- **THEN** neither the 201 body nor the library list entry for that Asset holds `media_type` or `processing_messages`

#### Scenario: Unknown or malformed id
- **WHEN** a signed-in administrator reads an id that no Asset has, or the id `not-an-id`
- **THEN** the response is 404 and contains no library data

#### Scenario: A derived Asset's id
- **WHEN** a signed-in administrator reads the id of a preview
- **THEN** the response is 404 and contains no library data

#### Scenario: Database unavailable
- **WHEN** a read passes the session check but PostgreSQL becomes unavailable before the query
- **THEN** the response is 503 and does not claim the Asset is missing or has no facets

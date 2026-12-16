## ADDED Requirements

### Requirement: The upload does not wait for its Operators

A first upload SHALL answer 201 once the Asset, its version and its
processing goal are committed. It SHALL NOT run an Operator itself, and
SHALL NOT wait for any run of the goal. The 201 body's `asset` SHALL have
`preview_url` `null` and `processing` `pending`, the state committed with
the goal, even when the worker has already taken the goal. The
processing-goals capability says how the worker carries out the goal.

#### Scenario: A large TIFF answers at once
- **WHEN** Nova uploads `m42.tif`, a 90 MiB TIFF, and the server answers 201
- **THEN** the body's `asset.preview_url` is `null` and its `asset.processing` is `pending`

#### Scenario: The upload answers while a run has not ended
- **WHEN** a host's goal names first a test Operator that does not end until the test releases it, and Nova uploads `nebula.png`
- **THEN** the server answers 201 with `asset.processing` `pending` while that Operator's run is still `running`

#### Scenario: Reading the Asset straight after the answer
- **WHEN** Nova reads the Asset of `nebula.png` straight after its upload answered 201, before the worker has taken its goal
- **THEN** its `facets` is `[]`, its `preview_url` is `null` and its `processing` is `pending`

### Requirement: The Library shows each image's processing state

The Library SHALL show, under each image's name, the word for its
`processing` state: `Pending`, `Running`, `Blocked`, `Done` for `satisfied`,
or `Needs attention` for `needs_attention`. It SHALL show the state as of
the list's last load, and SHALL NOT change it until the list loads again.
A list entry whose `processing` is not one of the five states SHALL make the
list not valid, so the Library shows its library error and Retry control.

#### Scenario: A new upload shows Pending
- **WHEN** Nova uploads `nebula.png`, the server answers 201, and the list that the answer causes gives it `processing` `pending`
- **THEN** the Library shows `Pending` under the name `nebula.png`

#### Scenario: The state as of the last load
- **WHEN** the Library lists `nebula.png` as `pending`, and its goal then becomes `satisfied` with no new list request
- **THEN** the Library still shows `Pending` under `nebula.png`
- **AND** after the list loads again, it shows `Done`

#### Scenario: Each state's word
- **WHEN** the list gives five images the states `pending`, `running`, `blocked`, `satisfied` and `needs_attention`
- **THEN** the Library shows `Pending`, `Running`, `Blocked`, `Done` and `Needs attention` under their names

#### Scenario: A state the Library does not know
- **WHEN** the list gives an image the `processing` value `finished`
- **THEN** the Library shows its library error and Retry control

## MODIFIED Requirements

### Requirement: Upload records the image's file size

The processing goal of each new version SHALL include a run of the image
pack's file-size Operator over that version, started by the uploading
administrator. The upload does not wait for the run. When the run succeeded,
reading the Asset SHALL return its file size; when it did not, "A failed
Operator run does not fail the upload" applies. Images saved before goals
existed SHALL get their file size when their goal is carried out, if they
lack it.

#### Scenario: A new upload has its file size
- **WHEN** Nova uploads a PNG of 1,234,567 bytes, the server answers 201, and its goal is carried out
- **THEN** reading that Asset returns the facet `image.file-size` with the value 1234567 and the unit `bytes`
- **AND** one operation run of the file-size Operator exists for its version, with outcome `succeeded`, started by Nova

### Requirement: A client that goes away does not stop the save or the run

Once the upload has passed its last cancellation check, a client that closes
its connection SHALL NOT stop the Asset's save or the recording of its
goal. The goal's file-size, header and preview runs SHALL end as they would
have with the client connected.

#### Scenario: The client goes away while the Asset is being saved
- **WHEN** the client closes its connection after the upload has passed its last cancellation check and before the Asset's transaction commits
- **THEN** the Asset and its goal are saved, and once the goal is carried out, one file-size run, one header run and one preview run are recorded for its version, each with outcome `succeeded`
- **AND** reading the Asset afterwards returns its file size, width and height and a `preview_url`

#### Scenario: The client goes away during the run
- **WHEN** the client closes its connection after the 201 answer and before the goal's runs have ended
- **THEN** the file-size run, the header run and the preview run all end `succeeded`, and reading the Asset afterwards returns its file size, width and height and a `preview_url`

### Requirement: Upload records the image's dimensions

After the file-size run ends, the processing goal of each new version SHALL
run the image pack's header Operator over that version, started by the
uploading administrator. When the header run succeeded, reading the Asset
SHALL return the width and height from the file's header, read by the format
that the file's bytes show, not its name. Images saved before goals existed
SHALL get their width and height when their goal is carried out.

#### Scenario: A new upload has its dimensions
- **WHEN** Nova uploads a PNG of 4,096 by 2,160 pixels, and its goal is carried out with a successful header run
- **THEN** reading that Asset returns `image.width` with the value 4096 and `image.height` with the value 2160, each with the unit `pixels`
- **AND** one operation run of the header Operator exists for its version, with outcome `succeeded`, started by Nova

#### Scenario: The bytes decide the format, not the name
- **WHEN** Nova uploads a file named `m31.jpg` that holds the PNG bytes of a 32 by 24 pixel image, and its goal is carried out
- **THEN** reading that Asset returns the `media_type` `image/png`, `image.width` with the value 32 and `image.height` with the value 24

#### Scenario: An image saved before this change
- **WHEN** the server starts with this change over a database that holds an Asset whose only facet is its file size, and its goal is carried out
- **THEN** its `facets` hold `image.file-size`, `image.height` and `image.width`, and one header run exists for its version

### Requirement: A failed Operator run does not fail the upload

The upload's answer SHALL NOT depend on any Operator run: it does not wait
for them. When a goal's file-size, header or preview run fails, its
Operator stops abnormally, or core refuses what it proposed, the Asset and
its version SHALL remain. Core SHALL record the run failed, with its reason
and none of its values or Assets, when it can. No run SHALL stop the next
run or remove another run's values, and the server SHALL go on answering
requests.

#### Scenario: The header run fails
- **WHEN** Nova uploads a file of 1,000 bytes that starts with the JPEG signature but has no readable frame header, and its goal is carried out
- **THEN** the upload answered 201, the Library lists the image, and reading the Asset returns only the facet `image.file-size`, with the value 1000
- **AND** the header run is `failed` with the reason `the JPEG header could not be read`

#### Scenario: The file-size run fails
- **WHEN** Nova uploads a PNG, and the file-size run of its goal fails
- **THEN** the upload answered 201, the Library lists the image, and reading the Asset returns no `image.file-size` facet
- **AND** the file-size run is `failed` with a reason, and a header run and a preview run are still recorded for its version

#### Scenario: The preview run fails
- **WHEN** Nova uploads a TIFF whose first image is CMYK, 800 by 600 pixels, and its goal is carried out
- **THEN** the upload answered 201, reading the Asset returns `preview_url` `null`, the `media_type` `image/tiff`, `image.width` 800 and `image.height` 600
- **AND** the preview run is `failed` with the reason `the TIFF image type is not supported`

#### Scenario: A run's Operator panics
- **WHEN** Nova uploads a PNG and an Operator of its goal panics
- **THEN** the upload answered 201 and that operation run is `failed` with a reason that says the Operator stopped
- **AND** the server answers the next request

#### Scenario: A run cannot be recorded
- **WHEN** Nova uploads a PNG and PostgreSQL refuses the runs' records after the Asset is saved
- **THEN** the upload answered 201 and the Asset and its version remain

#### Scenario: A failed run whose outcome cannot be recorded
- **WHEN** Nova uploads a file of 1,000 bytes that starts with the JPEG signature but has no readable frame header, and PostgreSQL refuses every update to the runs' outcomes after the Asset is saved
- **THEN** the upload answered 201, the Asset and its version remain, and reading the Asset returns no `image.width` or `image.height` facet
- **AND** the server log has a line that starts `image.read-header run not recorded for asset <id>:`

### Requirement: A repeat upload answers 409 with the existing Asset

When ingest finds the existing Asset for an upload, as the asset-library
capability defines, `POST /api/assets` SHALL answer 409 Conflict with a JSON
body holding an `asset` object for the found Asset. The object SHALL use the
same entry fields as the library list and the 201 answer: `id`, `kind`,
`name`, `current_version_id`, `original_url`, `preview_url` and
`processing`. A first upload SHALL still answer 201. A failed publication
SHALL still answer 503, not 409.

#### Scenario: The same PNG again
- **WHEN** Nova uploads `nebula.png`, its goal is carried out, and Nova then uploads the same bytes as `m31-final.png`
- **THEN** the first answer is 201 and the second is 409
- **AND** the 409 body's `asset` has the first answer's `id`, `current_version_id` and `original_url`, the `preview_url` `/api/assets/<id>/preview`, `processing` `satisfied`, and `name` `nebula.png`

#### Scenario: A repeat of an image with no preview
- **WHEN** Nova uploads a CMYK TIFF whose preview run fails, and then uploads the same bytes again
- **THEN** the second answer is 409, its `asset.preview_url` is `null` and its `asset.processing` is `needs_attention`

#### Scenario: A refused upload is not a repeat
- **WHEN** Nova uploads plain text named `nebula.png`
- **THEN** the answer is 415, and not 409

#### Scenario: The stored object of the existing Asset is damaged
- **WHEN** Nova uploads `nebula.png`, its stored object's bytes then change, and Nova uploads the same bytes again
- **THEN** the second answer is 503, and not 409
- **AND** the library still holds one original and its one version, and the original's stored object is unchanged

### Requirement: Upload makes a preview of each new image

After the header run ends, the processing goal of each new version SHALL run
the image pack's preview Operator over that version, started by the
uploading administrator. Once the preview run has succeeded, reading the
Asset and listing the library SHALL give its `preview_url`. A repeat upload,
answered 409, SHALL run no Operator. Images saved before goals existed SHALL
get a preview when their goal is carried out.

#### Scenario: A TIFF upload gets its preview
- **WHEN** Nova uploads `m42.tif`, an 8-bit RGB TIFF of 800 by 600 pixels, and its goal's preview run succeeds
- **THEN** reading the Asset returns the `preview_url` `/api/assets/<id>/preview`
- **AND** one operation run of the preview Operator exists for its version, with outcome `succeeded`, started by Nova

#### Scenario: A PNG upload gets its preview too
- **WHEN** Nova uploads `nebula.png`, and its goal is carried out
- **THEN** reading the Asset returns the `preview_url` `/api/assets/<id>/preview`, and the preview's bytes are a JPEG

#### Scenario: The runs go in order
- **WHEN** Nova uploads `nebula.png`, and its goal is carried out
- **THEN** the file-size run ends before the header run starts, and the header run ends before the preview run starts

#### Scenario: An image saved before this change
- **WHEN** the server starts with this change over a database that holds `nebula.png`, which has no preview, and its goal is carried out
- **THEN** reading the Asset returns the `preview_url` `/api/assets/<id>/preview`, and one preview run exists for its version

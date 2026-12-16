## ADDED Requirements

### Requirement: The asset page shows the processing state

While its image is collapsed, the asset page SHALL show a `Processing` line
under the facts, with the word for the Asset's `processing` state: `Pending`
for `pending`, `Running` for `running`, `Blocked` for `blocked`, `Done` for
`satisfied` and `Needs attention` for `needs_attention`. The line SHALL show
the state as of the page's last load, and SHALL NOT change until the page
loads again. An answer whose `processing` is not one of those five states,
or whose `processing_messages` is not an array of text, SHALL count as not a
valid Asset.

#### Scenario: A satisfied goal
- **WHEN** Nova opens the asset page of `nebula.png`, whose goal is `satisfied`
- **THEN** the page shows its facts, and under them the line `Processing` with `Done`

#### Scenario: A goal waiting for the worker
- **WHEN** Nova opens the asset page of `m42.tif` straight after its upload answered 201, while its goal is `pending`
- **THEN** the page shows the line `Format` with `TIFF`, no other fact line, and the line `Processing` with `Pending`

#### Scenario: A state the page does not know
- **WHEN** the server answers the asset page's request with `processing` `finished`
- **THEN** the page shows `The image could not be loaded.` and a Retry button

### Requirement: The asset page says why processing needs attention

When the Asset's `processing` is `needs_attention`, the asset page SHALL
show each of its `processing_messages`, in order, as literal text, under the
`Processing` line. In any other state it SHALL show no message. The page
SHALL name no Operator, run or time.

#### Scenario: The preview run failed
- **WHEN** Nova opens the asset page of `cmyk.tif`, whose goal needs attention with the message `the TIFF image type is not supported`
- **THEN** the page shows the line `Processing` with `Needs attention`, and under it `the TIFF image type is not supported`

#### Scenario: Two runs failed
- **WHEN** Nova opens the asset page of an Asset whose goal needs attention with the messages `the JPEG header could not be read` and `the JPEG image could not be decoded`
- **THEN** the page shows both messages, in that order, under the `Processing` line

#### Scenario: A message holds markup
- **WHEN** a goal's message includes HTML markup
- **THEN** the page shows it as literal text and runs no markup

#### Scenario: A blocked goal
- **WHEN** Nova opens the asset page of an Asset whose goal is `blocked`
- **THEN** the page shows the line `Processing` with `Blocked`, and no message

## MODIFIED Requirements

### Requirement: The asset page shows the image through its preview

The asset page SHALL show the image from the Asset's `preview_url`. When the
`preview_url` is `null`, it SHALL show the image from the `original_url`.
When the browser cannot show that image, "An image that cannot display
keeps its name on the page" applies. An answer whose `preview_url` is
neither `null` nor `/api/assets/<id>/preview` for the page's own Asset SHALL
count as not a valid Asset.

#### Scenario: A TIFF's page
- **WHEN** Nova opens the asset page of `m42.tif`, an 8-bit RGB TIFF of 800 by 600 pixels whose goal is `satisfied`
- **THEN** the page shows the image from `/api/assets/<id>/preview`, the name `m42.tif`, and these lines in this order: `Format` with `TIFF`, `File size` with its bytes, `Height` with `600 pixels`, and `Width` with `800 pixels`

#### Scenario: An image saved before this change
- **WHEN** Nova opens the asset page of `nebula.png`, saved before this change, whose goal is `pending` and whose `preview_url` is `null`
- **THEN** the page shows the image from `/api/assets/<id>/original`

#### Scenario: A TIFF whose preview run failed
- **WHEN** Nova opens the asset page of `cmyk.tif`, whose preview run failed, and the browser cannot show its original
- **THEN** the page shows its name, the line `Format` with `TIFF` and its other facts beside `This image could not be displayed.`
- **AND** the page shows `Needs attention` and the message `the TIFF image type is not supported`

#### Scenario: A preview address from elsewhere
- **WHEN** the server answers the asset page's request with a `preview_url` of `https://example.com/x.jpg`
- **THEN** the page shows `The image could not be loaded.` and a Retry button

## REMOVED Requirements

### Requirement: The asset page shows no processing failure

**Reason**: Nova now sees why processing failed. "The asset page says why
processing needs attention" shows each failed run's message, as decision
D15 of this change records.

**Migration**: None for users. A test that asserted no message about a
failed run now asserts the `Processing` line and the run's message.

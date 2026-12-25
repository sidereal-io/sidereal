# asset-page Specification

## Purpose

Let Nova open one image from the Library on its own page, at its own
address, and read the facts that Sidereal has recorded about it.

## Requirements

### Requirement: An image in the Library opens its page

Each image in the Library SHALL be a link to its asset page, at the address
`/assets/<id>`, where `<id>` is the Asset's id. Following the link SHALL show
the asset page without reloading the document. The browser's Back action on
the asset page SHALL show the Library again.

#### Scenario: Nova opens an image
- **WHEN** Nova, signed in, clicks the image `nebula.png` in the Library
- **THEN** the address becomes `/assets/<id>` for that Asset and the asset page for `nebula.png` shows
- **AND** the document was not reloaded

#### Scenario: Back returns to the Library
- **WHEN** Nova uses the browser's Back action on an asset page they opened from the Library
- **THEN** the address is `/` and the Library shows

### Requirement: An upload in progress goes on while the asset page shows

An upload that is still sending when Nova opens an asset page SHALL keep
sending. The asset page SHALL show no upload status. When Nova returns to the
Library, it SHALL show that upload as it now stands: still in progress, or
its result. While it is in progress, the signed-in view SHALL send no
second upload request, on either screen.

#### Scenario: Nova opens an image while an upload is sending
- **GIVEN** Nova has chosen `m31.png` and its upload request is still pending
- **WHEN** Nova opens the asset page of `nebula.png` and then goes back to the Library
- **THEN** the asset page showed no upload status, and the upload request was not aborted
- **AND** the Library shows `Uploading m31.png…` and its Upload button is disabled
- **AND** choosing another file sends no second upload request

#### Scenario: The upload ends while the asset page shows
- **GIVEN** Nova opened the asset page of `nebula.png` while the upload of `m31.png` was pending
- **WHEN** the server answers that upload with 201, and Nova then goes back to the Library
- **THEN** the Library lists `m31.png` and shows no `Uploading` line

### Requirement: The asset page shows the image, its name and its facts

While its image is collapsed, the asset page SHALL show the image whole, its
name as literal text, and then its facts: the `Format` line, then one line
for each facet the server returns, in the server's order. Each facet line
SHALL show the facet's label, then its value in the format that the
requirement for its type gives, then its unit. A line with an empty unit
SHALL show no unit. Every value and unit SHALL be in the mono face. The
page SHALL show no provenance.

#### Scenario: A new upload's page
- **WHEN** Nova opens the asset page of `nebula.png`, uploaded after this change, a PNG of 1,234,567 bytes and 4,096 by 2,160 pixels
- **THEN** the page shows the image, the name `nebula.png`, and these lines in this order: `Format` with `PNG`, `File size` with `1,234,567 bytes`, `Height` with `2,160 pixels`, and `Width` with `4,096 pixels`
- **AND** each value and unit is in the mono face, and the `Format` line shows no unit

#### Scenario: A frame's exposure facts
- **WHEN** Nova opens the asset page of `light.fits`, a frame of 5,760 bytes and 8 by 8 pixels whose `astro.fits.exposure-time` is 300, `astro.fits.gain` 100, `astro.fits.offset` 50 and `astro.fits.sensor-temperature` -9.899999618530273
- **THEN** the page shows these lines in this order: `Format` with `FITS`, `Exposure time` with `300 seconds`, `Gain` with `100`, `Offset` with `50`, `Sensor temperature` with `-9.9 °C`, `File size` with `5,760 bytes`, `Height` with `8 pixels` and `Width` with `8 pixels`

#### Scenario: A frame's capture facts
- **WHEN** Nova opens the asset page of `light.fits`, a frame of 5,760 bytes and 8 by 8 pixels whose `astro.fits.camera` is `ZWO ASI2600MM Pro`, `astro.fits.capture-time` `2026-12-19T21:04:33.120Z`, `astro.fits.filter` `Ha`, `astro.fits.frame-type` `Light Frame` and `astro.fits.object` `M 31`
- **THEN** the page shows these lines in this order: `Format` with `FITS`, `Camera` with `ZWO ASI2600MM Pro`, `Capture time` with `2026-12-19 21:04:33 UTC`, `Filter` with `Ha`, `Frame type` with `Light Frame`, `Object` with `M 31`, `File size` with `5,760 bytes`, `Height` with `8 pixels` and `Width` with `8 pixels`
- **AND** each value is in the mono face, and the five capture lines show no unit

#### Scenario: An image with only its file size
- **WHEN** Nova opens the asset page of a PNG uploaded after Sidereal began recording file sizes but before this change, whose `image.file-size` is 1234567
- **THEN** the page shows its image, its name, the line `Format` with `PNG` and then only the line `File size` with `1,234,567 bytes`

#### Scenario: An image uploaded before Sidereal recorded any facts
- **WHEN** Nova opens the asset page of a JPEG that has no facet values
- **THEN** the page shows its image, its name and only the line `Format` with `JPEG`

#### Scenario: A name or label holds markup
- **WHEN** an Asset's name or a facet's label includes HTML markup
- **THEN** the page shows it as literal text and runs no markup

#### Scenario: The page after collapsing
- **GIVEN** Nova expanded the image of `nebula.png`
- **WHEN** Nova collapses it
- **THEN** the page shows the image whole, the name `nebula.png` and its facts, as before it expanded

### Requirement: The asset page leads back to the Library

The asset page SHALL have a `Library` link that shows the Library at `/`
without reloading the document.

#### Scenario: Nova goes back by the link
- **WHEN** Nova follows the `Library` link on an asset page
- **THEN** the address is `/` and the Library shows, without a document reload

### Requirement: The asset page's address survives a reload

Opening `/assets/<id>` directly, or reloading it, SHALL show that Asset's
page to a signed-in administrator. A visitor with no valid session SHALL see
the access forms and no data of that Asset. After that visitor signs in, the
asset page for the address SHALL show.

#### Scenario: Nova reloads the page
- **WHEN** Nova, signed in, reloads `/assets/<id>` for `nebula.png`
- **THEN** the asset page for `nebula.png` shows again, with its facts

#### Scenario: A signed-out visitor opens the address
- **WHEN** a visitor with no valid session opens `/assets/<id>`
- **THEN** the page shows the sign-in form and no name, image or facet of that Asset
- **AND** after the visitor signs in, the asset page for that Asset shows

### Requirement: The asset page's states are distinct

While it waits for the server, the asset page SHALL show
`Loading the image…`. When the server answers 404, it SHALL show
`This image is not in the library.` and the `Library` link. When the request
fails, or the answer is not a valid Asset with a media type and facets, it
SHALL show `The image could not be loaded.` and a Retry button that asks
again. A valid media type is text that is not empty. A failed load SHALL NOT
show a `Format` line or any other fact.

#### Scenario: Nova moves from one asset page to another
- **GIVEN** the asset page of `nebula.png` has loaded, and the request for `m31.png`'s Asset is still pending
- **WHEN** the address changes from `nebula.png`'s asset page to `m31.png`'s, through the browser's history
- **THEN** the page shows `Loading the image…` and no name, image or fact of `nebula.png`

#### Scenario: An Asset that does not exist
- **WHEN** Nova opens `/assets/<id>` with an id that no Asset has
- **THEN** the page shows `This image is not in the library.` and the `Library` link

#### Scenario: The server cannot answer
- **WHEN** the request for the Asset returns 503, fails on the network, or returns a body that is not a valid Asset with facets
- **THEN** the page shows `The image could not be loaded.` and a Retry button, and no `Format` line
- **AND** pressing Retry asks the server again

#### Scenario: An answer without a media type
- **WHEN** the request for the Asset returns 200 with an Asset whose `media_type` is missing, empty, or not text
- **THEN** the page shows `The image could not be loaded.` and a Retry button, and no `Format` line

### Requirement: An image that cannot display keeps its name on the page

When the browser cannot load or decode the image, the asset page SHALL keep
the name and the facts visible and show `This image could not be displayed.`
in the image's place.

#### Scenario: The image cannot render
- **WHEN** the asset page's image fails to load in the browser
- **THEN** its name and facts remain visible beside `This image could not be displayed.`

### Requirement: Ending the session hides the asset page

Signing out or losing the session on the asset page SHALL hide the Asset's
data. An answer that arrives later SHALL NOT show it again.

#### Scenario: The session ends while the page loads
- **WHEN** the session ends while the asset page's request is pending
- **THEN** the page shows the sign-in form, and the later answer shows no data of the Asset

### Requirement: The asset page follows DESIGN.md

The asset page SHALL follow the asset page section of DESIGN.md and use only
its tokens. Its image SHALL have square corners and SHALL NOT be cropped.
While the image is expanded and zoomed in, parts of it lie outside the
window; they are only out of view, not cut off, and panning brings them
into view.

#### Scenario: The page uses tokens
- **WHEN** the web unit tests read the asset page's stylesheet
- **THEN** every color, size, spacing and font value it uses is a token that DESIGN.md defines

### Requirement: The asset page shows the image's format

The first fact line of every asset page SHALL be `Format`, from the Asset's
media type, with no unit. The media type `image/png` SHALL show as `PNG`,
`image/jpeg` as `JPEG`, `image/tiff` as `TIFF`, `image/fits` as `FITS`, and
any other media type as literal text, exactly as the server returns it.

#### Scenario: A JPEG's page
- **WHEN** Nova opens the asset page of an Asset whose media type is `image/jpeg`
- **THEN** the page's first fact line is `Format` with `JPEG`

#### Scenario: A TIFF's format
- **WHEN** Nova opens the asset page of an Asset whose media type is `image/tiff`
- **THEN** the page's first fact line is `Format` with `TIFF`

#### Scenario: A frame's format
- **WHEN** Nova opens the asset page of an Asset whose media type is `image/fits`
- **THEN** the page's first fact line is `Format` with `FITS`

#### Scenario: A media type the page does not know
- **WHEN** Nova opens the asset page of an Asset whose media type is `image/x-test`
- **THEN** the page's first fact line is `Format` with `image/x-test`

#### Scenario: A media type holds markup
- **WHEN** an Asset's media type includes HTML markup
- **THEN** the `Format` line shows it as literal text and runs no markup

### Requirement: The asset page shows the image through its preview

The asset page SHALL show the image from the Asset's `preview_url`. When the
`preview_url` is `null`, it SHALL show the image from the `original_url`,
apart from a frame, as "A frame with no preview says so on the page"
says. When the browser cannot show that image, "An image that
cannot display keeps its name on the page" applies. An answer whose
`preview_url` is neither `null` nor `/api/assets/<id>/preview` for the
page's own Asset SHALL count as not a valid Asset.

#### Scenario: A TIFF's page
- **WHEN** Nova opens the asset page of `m42.tif`, an 8-bit RGB TIFF of 800 by 600 pixels whose goal is `satisfied`
- **THEN** the page shows the image from `/api/assets/<id>/preview`, the name `m42.tif`, and these lines in this order: `Format` with `TIFF`, `File size` with its bytes, `Height` with `600 pixels`, and `Width` with `800 pixels`

#### Scenario: An image saved before this change
- **WHEN** Nova opens the asset page of `nebula.png`, saved before this change, whose goal is `pending` and whose `preview_url` is `null`
- **THEN** the page shows the image from `/api/assets/<id>/original`

#### Scenario: A TIFF with no preview still loads its original
- **WHEN** Nova opens the asset page of `m42.tif`, whose media type is `image/tiff` and whose `preview_url` is `null`
- **THEN** the page shows the image from `/api/assets/<id>/original`, not `No preview yet.`

#### Scenario: A TIFF whose preview run failed
- **WHEN** Nova opens the asset page of `cmyk.tif`, whose preview run failed, and the browser cannot show its original
- **THEN** the page shows its name, the line `Format` with `TIFF` and its other facts beside `This image could not be displayed.`
- **AND** the page shows `Needs attention` and the message `the TIFF image type is not supported`

#### Scenario: A preview address from elsewhere
- **WHEN** the server answers the asset page's request with a `preview_url` of `https://example.com/x.jpg`
- **THEN** the page shows `The image could not be loaded.` and a Retry button

### Requirement: The asset page shows the processing state

While its image is collapsed, the asset page SHALL show a `Processing` line
under the facts, with the word for the Asset's `processing` state that the
Library shows: `Pending`, `Running`, `Blocked`, `Done` for `satisfied`, or
`Needs attention`. The line SHALL show the state as of the page's last load
until the page loads again. An answer whose `processing` is not one of those
five states, or whose `processing_messages` is not an array of text, SHALL count as not a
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

### Requirement: A frame with no preview says so on the page

When the Asset's `preview_url` is `null` and its media type is `image/fits`,
the asset page SHALL show the text `No preview yet.` in the image's place,
in the box that "An image that cannot display keeps its name on the page"
uses. It SHALL NOT request the original, and SHALL offer no `Expand`
control. The name and the facts SHALL show as for any other Asset.

#### Scenario: A frame's page
- **WHEN** Nova opens the asset page of `m42.fits`, the sample frame of 5,760 bytes and 8 by 8 pixels, whose goal is `satisfied` and whose `preview_url` is `null`
- **THEN** the page shows `No preview yet.` in the image's place, the name `m42.fits`, the lines `Format` with `FITS`, `File size` with `5,760 bytes`, `Height` with `8 pixels` and `Width` with `8 pixels`, in that order, and the line `Processing` with `Done`
- **AND** the page makes no request to `/api/assets/<id>/original` and shows no `Expand` control

#### Scenario: A frame that has a preview
- **WHEN** Nova opens the asset page of an Asset whose media type is `image/fits` and whose `preview_url` is `/api/assets/<id>/preview`
- **THEN** the page shows the image from `/api/assets/<id>/preview`, not `No preview yet.`

### Requirement: The asset page formats each value by its type

The asset page SHALL show a count with every digit, grouped in threes by
commas. Except where "The asset page keeps extreme decimals short" says
otherwise, it SHALL show a decimal rounded to at most 6 significant digits,
with no zeros at the end of the fraction, no decimal point when no
fraction is left, and the digits before any decimal point grouped in
threes by commas.

#### Scenario: How decimals show
- **WHEN** Nova opens asset pages whose decimal facet values are, in turn, 0.5, 0.00005, 1234.5, 300.25 and 123456.7
- **THEN** each value shows as, in turn, `0.5`, `0.00005`, `1,234.5`, `300.25` and `123,457`

#### Scenario: A long sensor reading
- **WHEN** Nova opens the asset page of a frame whose `astro.fits.sensor-temperature` is -9.899999618530273
- **THEN** its `Sensor temperature` line shows `-9.9 °C`

#### Scenario: A count keeps every digit
- **WHEN** Nova opens the asset page of an image whose `image.file-size` is 9007199254740991
- **THEN** its `File size` line shows `9,007,199,254,740,991 bytes`

### Requirement: The asset page keeps extreme decimals short

The asset page SHALL show a decimal whose size is 10^21 or more, or less
than 10^-6 but not zero, in scientific notation, rounded to at most 6
significant digits. It SHALL show negative zero as `0`.

#### Scenario: Very large and very small decimals
- **WHEN** Nova opens asset pages whose decimal facet values are, in turn, 1e300, 5e-324, 1.5e-7 and negative zero
- **THEN** each value shows as, in turn, `1E300`, `5E-324`, `1.5E-7` and `0`

### Requirement: The asset page checks each facet's type

The asset page SHALL count an answer as not a valid Asset when any facet
in it lacks a `type` of `count`, `decimal`, `text` or `timestamp`, or has
a value that does not fit its type. A count fits when it is a whole number
from 0 to 9,007,199,254,740,991, a decimal when it is a finite number, a
text when it is a string, and a timestamp as "The asset page accepts a
timestamp only as UTC text" says. "The asset page's states are distinct"
says what the page then shows.

#### Scenario: A type the page does not know
- **WHEN** the server answers the asset page's request with a facet whose `type` is `boolean`, or with a facet that has no `type`
- **THEN** the page shows `The image could not be loaded.` and a Retry button, and no `Format` line

#### Scenario: A count that is not a whole number
- **WHEN** the server answers the asset page's request with a facet whose `type` is `count` and whose value is 0.5 or -1
- **THEN** the page shows `The image could not be loaded.` and a Retry button

#### Scenario: A decimal that is not a number
- **WHEN** the server answers the asset page's request with a facet whose `type` is `decimal` and whose value is the text `"0.5"`
- **THEN** the page shows `The image could not be loaded.` and a Retry button

#### Scenario: A negative decimal
- **WHEN** the server answers the asset page's request with a facet whose `type` is `decimal` and whose value is -9.9
- **THEN** the page loads and shows that facet's line with `-9.9`

#### Scenario: A text that is not a string
- **WHEN** the server answers the asset page's request with a facet whose `type` is `text` and whose value is, in turn, the number 42 and `null`
- **THEN** the page shows `The image could not be loaded.` and a Retry button

### Requirement: The asset page shows a text value as written

The asset page SHALL show a text value as literal text, exactly as the
server gives it, with every space kept. A long text value SHALL wrap onto
more lines, at any character, and SHALL NOT widen the page.

#### Scenario: Text keeps its spaces
- **WHEN** Nova opens the asset page of a frame whose `astro.fits.object` is `NGC  7000`, with two spaces between its words
- **THEN** its `Object` line shows `NGC  7000`, with both spaces

#### Scenario: A text value holds markup
- **WHEN** Nova opens the asset page of a frame whose `astro.fits.object` is `<b>M 31</b>`
- **THEN** its `Object` line shows `<b>M 31</b>` as literal text, and the page runs no markup

#### Scenario: Long text wraps
- **WHEN** Nova opens the asset page of a frame whose `astro.fits.object` is 256 `M` characters with no space
- **THEN** its `Object` line shows all 256 characters, and the value wraps at any character, so the line never widens the page

### Requirement: The asset page shows a timestamp in UTC to the second

The asset page SHALL show a timestamp as `YYYY-MM-DD hh:mm:ss UTC`. It
SHALL drop the fraction of a second, not round it.

#### Scenario: How timestamps show
- **WHEN** Nova opens asset pages whose `astro.fits.capture-time` values are, in turn, `2026-12-19T21:04:33.999Z`, `2026-12-19T21:04:33.000Z` and `0001-01-01T00:00:00.000Z`
- **THEN** each `Capture time` line shows, in turn, `2026-12-19 21:04:33 UTC`, `2026-12-19 21:04:33 UTC` and `0001-01-01 00:00:00 UTC`

### Requirement: The asset page accepts a timestamp only as UTC text

A timestamp's value SHALL fit its type only when it is a string of the
form `YYYY-MM-DDThh:mm:ss`, then optionally a `.` and one or more digits,
then `Z`, for a date and time that exists from year 1 to year 9999, with
no leap second. Otherwise the asset page SHALL count the answer as not a
valid Asset.

#### Scenario: A timestamp that is not UTC text
- **WHEN** the server answers the asset page's request with a facet whose `type` is `timestamp` and whose value is, in turn, the number 1766178273120, `"2026-12-19 21:04:33"`, `"2026-12-19T21:04:33.120+01:00"`, `"2026-12-19T21:04:33.120"`, `"2026-02-30T21:04:33.000Z"`, `"0000-01-01T00:00:00Z"` and `"2026-12-19T23:59:60Z"`
- **THEN** the page shows `The image could not be loaded.` and a Retry button

#### Scenario: A timestamp the page accepts
- **WHEN** the server answers the asset page's request with facets whose `type` is `timestamp` and whose values are `"2026-12-19T21:04:33.120Z"` and `"2026-12-19T21:04:33Z"`
- **THEN** the page loads and shows each facet's line with `2026-12-19 21:04:33 UTC`

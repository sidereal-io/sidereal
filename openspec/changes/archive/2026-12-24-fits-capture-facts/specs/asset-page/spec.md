## MODIFIED Requirements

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

## ADDED Requirements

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

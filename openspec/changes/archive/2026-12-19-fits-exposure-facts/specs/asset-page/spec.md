## MODIFIED Requirements

### Requirement: The asset page shows the image, its name and its facts

While its image is collapsed, the asset page SHALL show the image whole, its
name as literal text, and then its facts: the `Format` line, then one line
for each facet the server returns, in the server's order. Each facet line
SHALL show the facet's label, then its value, as "The asset page formats
each value by its type" says, then its unit. A line with an empty unit
SHALL show no unit. Every value and unit SHALL be in the mono
face. The page SHALL show no provenance.

#### Scenario: A new upload's page
- **WHEN** Nova opens the asset page of `nebula.png`, uploaded after this change, a PNG of 1,234,567 bytes and 4,096 by 2,160 pixels
- **THEN** the page shows the image, the name `nebula.png`, and these lines in this order: `Format` with `PNG`, `File size` with `1,234,567 bytes`, `Height` with `2,160 pixels`, and `Width` with `4,096 pixels`
- **AND** each value and unit is in the mono face, and the `Format` line shows no unit

#### Scenario: A frame's exposure facts
- **WHEN** Nova opens the asset page of `light.fits`, a frame of 5,760 bytes and 8 by 8 pixels whose `astro.fits.exposure-time` is 300, `astro.fits.gain` 100, `astro.fits.offset` 50 and `astro.fits.sensor-temperature` -9.899999618530273
- **THEN** the page shows these lines in this order: `Format` with `FITS`, `Exposure time` with `300 seconds`, `Gain` with `100`, `Offset` with `50`, `Sensor temperature` with `-9.9 °C`, `File size` with `5,760 bytes`, `Height` with `8 pixels` and `Width` with `8 pixels`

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

## ADDED Requirements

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
in it lacks a `type` of `count` or `decimal`, or has a value that does not
fit its type. A count's value fits when it is a whole number from 0 to
9,007,199,254,740,991. A decimal's value fits when it is a finite number.
"The asset page's states are distinct" says what the page shows for an
answer that is not a valid Asset.

#### Scenario: A type the page does not know
- **WHEN** the server answers the asset page's request with a facet whose `type` is `text`, or with a facet that has no `type`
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

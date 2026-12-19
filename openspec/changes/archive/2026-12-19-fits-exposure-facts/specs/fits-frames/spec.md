## MODIFIED Requirements

### Requirement: The astro pack records a frame's file size

The astro pack SHALL register an Operator that accepts exactly
`image/fits`, lists the image pack's facet `image.file-size` as the only
facet it writes, and proposes, as its value, the number of bytes in the
version it reads. The astro pack SHALL declare no facet schema of its own
for a file's size.

#### Scenario: The sample frame's size
- **WHEN** core runs the astro pack's file-size Operator over a stored `image/fits` version of 5,760 bytes, with the `image.file-size` schema registered
- **THEN** the version's `image.file-size` value is 5760
- **AND** its provenance names the astro pack's file-size Operator and the astro pack's version

#### Scenario: What the Operator accepts and writes
- **WHEN** the astro pack registers
- **THEN** its file-size Operator accepts exactly `image/fits` and writes exactly `image.file-size`
- **AND** the only facet schemas the pack declares are `astro.fits.exposure-time`, `astro.fits.sensor-temperature`, `astro.fits.gain` and `astro.fits.offset`

### Requirement: Upload records a frame's file size

The processing goal of each new version SHALL run the astro pack's
file-size Operator over that version, after the image pack's file-size
Operator and before the image pack's header Operator, started by the
uploading administrator. For a frame, the image pack's Operators SHALL
count as done without a run. For a PNG, JPEG or TIFF, the astro pack's
file-size Operator SHALL count as done without a run.

#### Scenario: A frame's upload
- **WHEN** Nova uploads the sample frame as `m42.fits`, 5,760 bytes, the server answers 201, and its goal is carried out
- **THEN** reading that Asset returns the `media_type` `image/fits`, the `facets` `[{"name":"image.file-size","label":"File size","type":"count","value":5760,"unit":"bytes"},{"name":"image.height","label":"Height","type":"count","value":8,"unit":"pixels"},{"name":"image.width","label":"Width","type":"count","value":8,"unit":"pixels"}]`, the `preview_url` `null` and the `processing` `satisfied`
- **AND** one operation run of the astro pack's file-size Operator and one of `astro.read-header` exist for its version, each with outcome `succeeded`, started by Nova
- **AND** no run of the image pack's file-size, header or preview Operator exists for its version

#### Scenario: A PNG's upload
- **WHEN** Nova uploads `nebula.png`, and its goal is carried out
- **THEN** no run of the astro pack's file-size Operator exists for its version, its `image.file-size` provenance names the image pack's file-size Operator, and its goal is `satisfied`

### Requirement: The astro pack registers a header Operator for frames

The astro pack SHALL register a header Operator with the id
`astro.read-header`, separate from its file-size Operator. It SHALL accept
exactly `image/fits`. It SHALL list exactly these facets as the facets it
writes, in this order: the image pack's `image.width` and `image.height`,
then the astro pack's `astro.fits.exposure-time`,
`astro.fits.sensor-temperature`, `astro.fits.gain` and `astro.fits.offset`.
The astro pack SHALL declare no facet schema of its own for a width or a
height.

#### Scenario: What the Operator accepts and writes
- **WHEN** the astro pack registers
- **THEN** `astro.read-header` accepts exactly `image/fits` and writes exactly `image.width`, `image.height`, `astro.fits.exposure-time`, `astro.fits.sensor-temperature`, `astro.fits.gain` and `astro.fits.offset`, in that order
- **AND** the pack declares no schema named `image.width` or `image.height`

## ADDED Requirements

### Requirement: The astro pack declares the exposure facet schemas

When it registers, the astro pack SHALL declare these four facet schemas.
Each SHALL have the decimal value type, schema version 1, and describe the
Asset version.

| Name | Label | Unit |
|---|---|---|
| `astro.fits.exposure-time` | `Exposure time` | `seconds` |
| `astro.fits.sensor-temperature` | `Sensor temperature` | `°C` |
| `astro.fits.gain` | `Gain` | (empty) |
| `astro.fits.offset` | `Offset` | (empty) |

#### Scenario: The astro pack registers
- **WHEN** a Registry registers the astro pack
- **THEN** it keeps `astro.fits.exposure-time` with the label `Exposure time`, a decimal, the unit `seconds`, version 1 and the Asset version as what it describes
- **AND** it keeps `astro.fits.sensor-temperature` with the label `Sensor temperature`, a decimal, the unit `°C`, version 1 and the Asset version as what it describes
- **AND** it keeps `astro.fits.gain` with the label `Gain`, a decimal, an empty unit, version 1 and the Asset version as what it describes
- **AND** it keeps `astro.fits.offset` with the label `Offset`, a decimal, an empty unit, version 1 and the Asset version as what it describes
- **AND** the astro pack owns all four

### Requirement: The astro pack records a frame's exposure facts

In the run that reads the width and height, `astro.read-header` SHALL
read these keywords and propose each fact that has a usable value:

| Fact | Keywords, in order |
|---|---|
| `astro.fits.exposure-time` | `EXPTIME`, then `EXPOSURE` |
| `astro.fits.sensor-temperature` | `CCD-TEMP` |
| `astro.fits.gain` | `GAIN` |
| `astro.fits.offset` | `OFFSET` |

A fact whose keywords have no card SHALL get no value. A failed run SHALL
give no fact.

#### Scenario: A frame with all four facts
- **WHEN** core runs `astro.read-header` over a frame whose header gives `NAXIS` 2, `NAXIS1` 8, `NAXIS2` 8, `EXPTIME` `300.0`, `CCD-TEMP` `-9.899999618530273`, `GAIN` `100` and `OFFSET` `50`
- **THEN** the run succeeds, and the version's `astro.fits.exposure-time` is 300, its `astro.fits.sensor-temperature` is -9.899999618530273, its `astro.fits.gain` is 100 and its `astro.fits.offset` is 50
- **AND** its `image.width` and `image.height` are 8
- **AND** the provenance of each value names `astro.read-header` and the astro pack's version

#### Scenario: The sample frame has none of them
- **WHEN** core runs `astro.read-header` over the sample frame `mono-16-8x8.fits`
- **THEN** the run succeeds, and the version has `image.width` and `image.height` and no value of any `astro.fits.` facet

#### Scenario: Only the cooler's target
- **WHEN** core runs `astro.read-header` over a frame whose header has `SET-TEMP` `-10.0` and no `CCD-TEMP` card
- **THEN** the run succeeds, and the version has no `astro.fits.sensor-temperature` value

#### Scenario: A header that cannot be read
- **WHEN** core runs `astro.read-header` over a frame whose header gives `NAXIS` 1, `NAXIS1` 4096 and `EXPTIME` `300.0`
- **THEN** its run is `failed` with the reason `the FITS header could not be read`
- **AND** core stores no `astro.fits.exposure-time` value for that version

### Requirement: The first keyword with a card decides an exposure fact

The first keyword in an exposure fact's list that has a card SHALL decide
that fact, even when its value cannot be used: `astro.read-header` SHALL
NOT read a later keyword in the list for it. When a keyword is on more than
one card, the first card SHALL count.

#### Scenario: Exposure time from the second keyword
- **WHEN** core runs `astro.read-header` over a frame whose header has an `EXPOSURE` card with `60` and no `EXPTIME` card
- **THEN** the version's `astro.fits.exposure-time` is 60

#### Scenario: Both exposure keywords
- **WHEN** core runs `astro.read-header` over a frame whose header has `EXPOSURE` `60` on an earlier card and `EXPTIME` `120` on a later card
- **THEN** the version's `astro.fits.exposure-time` is 120

#### Scenario: The first keyword's value cannot be used
- **WHEN** core runs `astro.read-header` over a frame whose header has `EXPTIME` `'abc'` and `EXPOSURE` `60`
- **THEN** the run succeeds, and the version has no `astro.fits.exposure-time` value

#### Scenario: The first keyword's card has no value marker
- **WHEN** core runs `astro.read-header` over a frame whose header has an `EXPTIME` card with `EXPTIME  120` and no `= ` in bytes 9 and 10, and an `EXPOSURE` card with `60`
- **THEN** the run succeeds, and the version has no `astro.fits.exposure-time` value

#### Scenario: A keyword on two cards
- **WHEN** core runs `astro.read-header` over a frame whose header gives `GAIN` `100` and, on a later card, `GAIN` `200`
- **THEN** the version's `astro.fits.gain` is 100

### Requirement: A FITS exposure value is a decimal number

`astro.read-header` SHALL take an exposure fact's value from a card whose
bytes 9 and 10 are `= `: the text from byte 11 up to the first `/`, or to
the card's end, with the spaces around it removed. The text SHALL count as
a number only when it is, in this order: at most one `+` or `-`; digits
with at most one decimal point, and at least one digit; and, optionally, an
exponent of `E`, `e`, `D` or `d`, at most one `+` or `-`, and at least one
digit.

#### Scenario: Numbers in the forms frames use
- **WHEN** core runs `astro.read-header` over frames whose `EXPTIME` value is, in turn, `300`, `300.`, `.5`, `+0.5`, `1.5E+01`, `1.5D+01`, `1.5e1` and `0`
- **THEN** the version's `astro.fits.exposure-time` is, in turn, 300, 300, 0.5, 0.5, 15, 15, 15 and 0

#### Scenario: A value with a comment
- **WHEN** core runs `astro.read-header` over a frame whose `CCD-TEMP` card is `CCD-TEMP= -10.0 / sensor temperature in C`
- **THEN** the version's `astro.fits.sensor-temperature` is -10

### Requirement: An exposure value that cannot be used gives no value

A card without `= ` in bytes 9 and 10, a value that does not count as a
number, a number that is not finite, and an exposure time below zero SHALL
each give that fact no value. The run SHALL still succeed with the width,
height and other facts.

#### Scenario: Values that are not numbers
- **WHEN** core runs `astro.read-header` over frames whose `GAIN` value is, in turn, `'100'`, `abc`, `T`, `1.2.3`, `1E`, `- 5`, `1 0`, `1E999` and nothing but spaces
- **THEN** each run succeeds with the frame's width and height, and its version has no `astro.fits.gain` value

#### Scenario: A card without its value marker
- **WHEN** core runs `astro.read-header` over a frame whose `OFFSET` card has `OFFSET  50` with no `= ` in bytes 9 and 10
- **THEN** the run succeeds, and the version has no `astro.fits.offset` value

#### Scenario: A negative exposure
- **WHEN** core runs `astro.read-header` over a frame whose header gives `EXPTIME` `-1.0` and `CCD-TEMP` `-1.0`
- **THEN** the run succeeds, the version has no `astro.fits.exposure-time` value, and its `astro.fits.sensor-temperature` is -1

### Requirement: Upload records a frame's exposure facts

The processing goal of each new frame SHALL record its exposure facts
through the `astro.read-header` run that records its width and height.
Frames uploaded before this change SHALL keep the facts they have.

#### Scenario: A frame's exposure facts after upload
- **WHEN** Nova uploads `light.fits`, a frame of 8 by 8 pixels whose header gives `EXPTIME` `300.0`, `CCD-TEMP` `-9.899999618530273`, `GAIN` `100` and `OFFSET` `50`, and its goal is carried out
- **THEN** its goal is `satisfied`
- **AND** reading that Asset returns, in this order, the facets `astro.fits.exposure-time` with the label `Exposure time`, the type `decimal`, the value 300 and the unit `seconds`; `astro.fits.gain` with `Gain`, `decimal`, 100 and an empty unit; `astro.fits.offset` with `Offset`, `decimal`, 50 and an empty unit; `astro.fits.sensor-temperature` with `Sensor temperature`, `decimal`, -9.899999618530273 and `°C`; then `image.file-size`, `image.height` 8 and `image.width` 8

#### Scenario: A frame with a value that cannot be used
- **WHEN** Nova uploads `light.fits`, a frame of 8 by 8 pixels whose header gives `GAIN` `'high'` and `OFFSET` `50`, and its goal is carried out
- **THEN** its goal is `satisfied` with no message
- **AND** reading that Asset returns `astro.fits.offset` 50, `image.height` 8 and `image.width` 8, and no `astro.fits.gain`

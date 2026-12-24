# fits-frames Specification

## Purpose

Let Nova bring a frame, one FITS image file, into the library through the
astro pack, and keep the sample frames that every FITS story tests against.

## Requirements

### Requirement: The astro pack's Source recognises a frame by its first header card

The astro pack SHALL register a Source with the id `astro.fits`. It SHALL
accept a candidate of at least 30 bytes whose first 10 bytes are
`SIMPLE  = ` (`SIMPLE`, two spaces, `=`, a space), and whose bytes 11 to 30
hold one `T` and otherwise only spaces (byte 0x20). For such a candidate it
SHALL propose an Asset of kind `image` with the media type `image/fits`. It
SHALL refuse any other candidate with the reason
`only FITS files are supported`.

#### Scenario: The sample frame
- **WHEN** a host runs the `astro.fits` Source over the sample frame `mono-16-8x8.fits`
- **THEN** the Source proposes an Asset of kind `image` with the media type `image/fits`, and its provenance names `astro.fits`

#### Scenario: The value is padded differently
- **WHEN** a host runs the `astro.fits` Source over a candidate whose first card is `SIMPLE  = ` followed by `T` at byte 11 and spaces to byte 80
- **THEN** the Source proposes an Asset with the media type `image/fits`

#### Scenario: A file that says it does not conform
- **WHEN** a host runs the `astro.fits` Source over a candidate whose first card is the sample frame's first card with `F` in place of `T`
- **THEN** the Source refuses it with the reason `only FITS files are supported`

#### Scenario: A file too short to hold the value
- **WHEN** a host runs the `astro.fits` Source over the 11 bytes `SIMPLE  = T`, and over the 29 bytes `SIMPLE  = ` followed by 18 spaces and `T`
- **THEN** the Source refuses each with the reason `only FITS files are supported`

#### Scenario: A character other than a space beside the value
- **WHEN** a host runs the `astro.fits` Source over a candidate of 80 bytes whose first 10 bytes are `SIMPLE  = `, whose byte 11 is a tab, whose byte 30 is `T` and whose other bytes are spaces, and over the same candidate with a line break in place of the tab
- **THEN** the Source refuses each with the reason `only FITS files are supported`

#### Scenario: Other bytes
- **WHEN** a host runs the `astro.fits` Source over a PNG, empty bytes, the 20 bytes `SIMPLE  =           ` with nothing after them, and the text `SIMPLE = T`
- **THEN** the Source refuses each with the reason `only FITS files are supported`

### Requirement: Only the first header card decides

The `astro.fits` Source SHALL decide from the candidate's first 30 bytes
alone. It SHALL NOT read any other part of the header or any pixel data,
and SHALL NOT look at the file's name or the client's media type.

#### Scenario: Only the first card decides
- **WHEN** a host runs the `astro.fits` Source over a candidate of 5,760 bytes whose first card is the sample frame's first card and whose other bytes are all zero
- **THEN** the Source proposes an Asset with the media type `image/fits`

#### Scenario: A misleading name
- **WHEN** Nova uploads the sample frame with the file name `nebula.png` and the client type `image/png`
- **THEN** the upload answers 201, and reading the Asset returns the `media_type` `image/fits`

### Requirement: The astro pack's Source names FITS as its format

The `astro.fits` Source SHALL name exactly one format, `FITS`, as the
formats it recognises.

#### Scenario: The astro pack registers
- **WHEN** the astro pack registers
- **THEN** its `astro.fits` Source names exactly the format `FITS`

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
- **AND** the only facet schemas the pack declares are `astro.fits.exposure-time`, `astro.fits.sensor-temperature`, `astro.fits.gain`, `astro.fits.offset`, `astro.fits.filter`, `astro.fits.object`, `astro.fits.frame-type`, `astro.fits.camera` and `astro.fits.capture-time`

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

### Requirement: Each sample frame is described beside it

The astro pack's test fixtures folder, `server/crates/packs/astro/tests/fixtures/`,
SHALL hold a `README.md` that lists every other file in the folder and
says how each was made, precisely enough for a person to make it again.
The folder SHALL hold the sample frame `mono-16-8x8.fits`: a synthetic,
single-image FITS file of 8 by 8 pixels with 16-bit integer samples, 5,760
bytes long.

#### Scenario: Every fixture is described
- **WHEN** a test lists the files in `server/crates/packs/astro/tests/fixtures/`
- **THEN** `README.md` names each file in the folder other than itself

#### Scenario: The first sample frame
- **WHEN** a test reads `mono-16-8x8.fits`
- **THEN** it is 5,760 bytes long, its header cards give `BITPIX` 16, `NAXIS` 2, `NAXIS1` 8 and `NAXIS2` 8, and the `astro.fits` Source accepts it

### Requirement: The astro pack registers a header Operator for frames

The astro pack SHALL register a header Operator with the id
`astro.read-header`, separate from its file-size Operator. It SHALL accept
exactly `image/fits`. As the facets it writes, it SHALL list exactly, in
this order: the image pack's `image.width` and `image.height`, the four
exposure facets, then the five capture facets, as the scenario names
them. The astro pack SHALL declare no facet schema of its own for a width
or a height.

#### Scenario: What the Operator accepts and writes
- **WHEN** the astro pack registers
- **THEN** `astro.read-header` accepts exactly `image/fits` and writes exactly `image.width`, `image.height`, `astro.fits.exposure-time`, `astro.fits.sensor-temperature`, `astro.fits.gain`, `astro.fits.offset`, `astro.fits.filter`, `astro.fits.object`, `astro.fits.frame-type`, `astro.fits.camera` and `astro.fits.capture-time`, in that order
- **AND** the pack declares no schema named `image.width` or `image.height`

### Requirement: The astro pack records a frame's pixel dimensions

`astro.read-header` SHALL read the frame's primary header, card by card
from the first byte to the `END` card. It SHALL propose `image.width` from
the value of `NAXIS1` and `image.height` from the value of `NAXIS2`, both
in one run, and SHALL ignore any further axis, such as `NAXIS3`.

#### Scenario: The sample frame
- **WHEN** core runs `astro.read-header` over a stored `image/fits` version of the sample frame `mono-16-8x8.fits`, with the image pack's schemas registered
- **THEN** the version's `image.width` is 8 and its `image.height` is 8
- **AND** the provenance of each value names `astro.read-header` and the astro pack's version

#### Scenario: A frame wider than it is tall
- **WHEN** core runs `astro.read-header` over a frame whose header gives `NAXIS` 2, `NAXIS1` 6000 and `NAXIS2` 4000
- **THEN** the version's `image.width` is 6000 and its `image.height` is 4000

#### Scenario: A colour cube
- **WHEN** core runs `astro.read-header` over a frame whose header gives `NAXIS` 3, `NAXIS1` 4144, `NAXIS2` 2822 and `NAXIS3` 3
- **THEN** the version's `image.width` is 4144 and its `image.height` is 2822

#### Scenario: A value in free format with a comment
- **WHEN** core runs `astro.read-header` over a frame whose `NAXIS1` card is `NAXIS1  = 6000 / length of data axis 1`, with the value starting at byte 11
- **THEN** the version's `image.width` is 6000

#### Scenario: A header of two blocks
- **WHEN** core runs `astro.read-header` over a frame whose header holds 40 cards, so its `END` card is in its second 2,880-byte block, with `NAXIS1` 6000 and `NAXIS2` 4000, and any read at or after byte 5,760 fails
- **THEN** the version's `image.width` is 6000 and its `image.height` is 4000

#### Scenario: A stored file that answers a few bytes per read
- **WHEN** core runs `astro.read-header` over the sample frame, and each read of its stored file returns one byte
- **THEN** the version's `image.width` is 8 and its `image.height` is 8

#### Scenario: Other cards between the axis cards
- **WHEN** core runs `astro.read-header` over a frame whose header holds a `DATE-OBS` card and a `COMMENT` card between its `NAXIS1` and `NAXIS2` cards
- **THEN** the version's `image.width` and `image.height` are the values of `NAXIS1` and `NAXIS2`

### Requirement: The FITS header Operator reads no pixel data

`astro.read-header` SHALL read no byte after the 2,880-byte header block
that holds the `END` card.

#### Scenario: The data after the header
- **WHEN** core runs `astro.read-header` over the sample frame, and any read at or after byte 2,880 fails
- **THEN** the run succeeds with `image.width` 8 and `image.height` 8

### Requirement: A FITS header that cannot be read fails the header run

When `astro.read-header` cannot read a width and a height from the header,
core SHALL store no value from its run. When core can record the outcome,
the run SHALL be `failed` with the reason `the FITS header could not be
read`. A header cannot be read when the bytes end before an `END` card,
when it has no `NAXIS`, `NAXIS1` or `NAXIS2` card, when one of their values
is not a whole number as "A FITS axis value is a whole number" says, when
`NAXIS` is below 2, or when `NAXIS1` or `NAXIS2` is 0.

#### Scenario: One axis
- **WHEN** core runs `astro.read-header` over a frame whose header gives `NAXIS` 1 and `NAXIS1` 4096
- **THEN** its run is `failed` with the reason `the FITS header could not be read`
- **AND** core stores no `image.width` or `image.height` value for that version

#### Scenario: No image in the primary header
- **WHEN** core runs `astro.read-header` over a frame whose header gives `NAXIS` 0
- **THEN** its run is `failed` with the reason `the FITS header could not be read`

#### Scenario: A missing axis length
- **WHEN** core runs `astro.read-header` over a frame whose header gives `NAXIS` 2 and `NAXIS1` 8 but has no `NAXIS2` card
- **THEN** its run is `failed` with the reason `the FITS header could not be read`

#### Scenario: An axis length of zero
- **WHEN** core runs `astro.read-header` over a frame whose header gives `NAXIS` 2, `NAXIS1` 0 and `NAXIS2` 8
- **THEN** its run is `failed` with the reason `the FITS header could not be read`

#### Scenario: No END card
- **WHEN** core runs `astro.read-header` over a version of 2,880 bytes that holds the sample frame's cards up to `NAXIS2` and then only spaces
- **THEN** its run is `failed` with the reason `the FITS header could not be read`

#### Scenario: The header ends early
- **WHEN** core runs `astro.read-header` over a version of 30 bytes that holds only `SIMPLE  = ` followed by 19 spaces and `T`
- **THEN** its run is `failed` with the reason `the FITS header could not be read`

### Requirement: A FITS axis value is a whole number

`astro.read-header` SHALL read the value of `NAXIS`, `NAXIS1` or `NAXIS2`
only from a card whose bytes 9 and 10 are `= `. The value is the text from
byte 11 up to the first `/`, or to the card's end. It SHALL count as a whole
number only when it holds one run of digits, with only spaces around it and
at most one `+` just before it, and is at most 9,007,199,254,740,991, the
largest count a facet can hold. When a keyword is on more than one card, the
first card SHALL count.

#### Scenario: Values that are not whole numbers
- **WHEN** core runs `astro.read-header` over frames whose `NAXIS1` value is, in turn, `8.0`, `'8'`, `-8`, `8 8`, `9007199254740992` and `99999999999999999999`
- **THEN** each run is `failed` with the reason `the FITS header could not be read`

#### Scenario: A value with a plus sign
- **WHEN** core runs `astro.read-header` over a frame whose `NAXIS1` value is `+6000`
- **THEN** the version's `image.width` is 6000

#### Scenario: A keyword on two cards
- **WHEN** core runs `astro.read-header` over a frame whose header gives `NAXIS1` 6000 and, on a later card, `NAXIS1` 10
- **THEN** the version's `image.width` is 6000

### Requirement: A failed read of a frame's stored file fails the header run

When any read of a stored frame's bytes fails before `astro.read-header`
reaches the `END` card, the Operator SHALL fail its run as a storage
problem, not as an unreadable header. Core SHALL store no value from the
run, and, when it can record the outcome, the run SHALL be `failed` with the
reason `the stored file could not be read`.

#### Scenario: The stored file cannot be read
- **WHEN** core runs `astro.read-header` over a stored version of the sample frame and the first read of its stored file fails
- **THEN** its run is `failed` with the reason `the stored file could not be read`
- **AND** core stores no `image.width` or `image.height` value for that version

#### Scenario: A read in the header's second block fails
- **WHEN** core runs `astro.read-header` over a frame whose header holds 40 cards, so its `END` card is in its second block, and any read at or after byte 2,880 fails
- **THEN** its run is `failed` with the reason `the stored file could not be read`

### Requirement: Upload records a frame's width and height

The processing goal of each new version SHALL run `astro.read-header` over
that version, after the image pack's header Operator and before the image
pack's preview Operator, started by the uploading administrator. For a PNG,
JPEG or TIFF, `astro.read-header` SHALL count as done without a run.

#### Scenario: A frame's dimensions after upload
- **WHEN** Nova uploads the sample frame as `m42.fits`, and its goal is carried out
- **THEN** reading that Asset returns `image.width` 8 and `image.height` 8, each labelled and with the unit `pixels`
- **AND** one operation run of `astro.read-header` exists for its version, with outcome `succeeded`, started by Nova

#### Scenario: A frame whose header cannot be read
- **WHEN** Nova uploads `bad.fits`, a file whose first card is the sample frame's first card and whose header gives `NAXIS` 1, and its goal is carried out
- **THEN** the upload answers 201, the goal is `needs_attention` with the one message `the FITS header could not be read`
- **AND** reading the Asset returns its `image.file-size` and no `image.width` or `image.height`

#### Scenario: A PNG's upload
- **WHEN** Nova uploads `nebula.png`, and its goal is carried out
- **THEN** no run of `astro.read-header` exists for its version, and its `image.width` provenance names `image.read-header`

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

### Requirement: The astro pack declares the capture facet schemas

When it registers, the astro pack SHALL declare these five facet schemas.
Each SHALL have an empty unit and schema version 1, and SHALL describe
the Asset version.

| Name | Label | Value type |
|---|---|---|
| `astro.fits.filter` | `Filter` | text |
| `astro.fits.object` | `Object` | text |
| `astro.fits.frame-type` | `Frame type` | text |
| `astro.fits.camera` | `Camera` | text |
| `astro.fits.capture-time` | `Capture time` | timestamp |

#### Scenario: The astro pack registers
- **WHEN** a Registry registers the astro pack
- **THEN** it keeps `astro.fits.filter` with the label `Filter`, `astro.fits.object` with `Object`, `astro.fits.frame-type` with `Frame type` and `astro.fits.camera` with `Camera`, each a text with an empty unit, version 1 and the Asset version as what it describes
- **AND** it keeps `astro.fits.capture-time` with the label `Capture time`, a timestamp with an empty unit, version 1 and the Asset version as what it describes
- **AND** the astro pack owns all five

### Requirement: The astro pack records a frame's capture facts

In the run that reads the width and height, `astro.read-header` SHALL
read these keywords and propose each fact that has a usable value:

| Fact | Keyword |
|---|---|
| `astro.fits.filter` | `FILTER` |
| `astro.fits.object` | `OBJECT` |
| `astro.fits.frame-type` | `IMAGETYP` |
| `astro.fits.camera` | `INSTRUME` |
| `astro.fits.capture-time` | `DATE-OBS` |

A fact whose keyword has no card SHALL get no value. A failed run SHALL
give no fact.

#### Scenario: A frame with all five facts
- **WHEN** core runs `astro.read-header` over a frame whose header gives `NAXIS` 2, `NAXIS1` 8, `NAXIS2` 8, `FILTER` `'Ha      '`, `OBJECT` `'M 31'`, `IMAGETYP` `'Light Frame'`, `INSTRUME` `'ZWO ASI2600MM Pro'` and `DATE-OBS` `'2026-12-19T21:04:33.12'`
- **THEN** the run succeeds, and the version's `astro.fits.filter` is `Ha`, its `astro.fits.object` is `M 31`, its `astro.fits.frame-type` is `Light Frame`, its `astro.fits.camera` is `ZWO ASI2600MM Pro` and its `astro.fits.capture-time` is 2026-12-19 21:04:33.120 UTC
- **AND** its `image.width` and `image.height` are 8
- **AND** the provenance of each value names `astro.read-header` and the astro pack's version

#### Scenario: The sample frame has none of them
- **WHEN** core runs `astro.read-header` over the sample frame `mono-16-8x8.fits`
- **THEN** the run succeeds, and the version has `image.width` and `image.height` and no value of any `astro.fits.` facet

#### Scenario: A header that cannot be read
- **WHEN** core runs `astro.read-header` over a frame whose header gives `NAXIS` 1, `NAXIS1` 4096 and `FILTER` `'Ha'`
- **THEN** its run is `failed` with the reason `the FITS header could not be read`
- **AND** core stores no `astro.fits.filter` value for that version

### Requirement: The first card of a capture keyword decides, as written

When a capture fact's keyword is on more than one card, the first card
SHALL decide that fact. `astro.read-header` SHALL record a text value as
the header writes it, with no change of case or spelling.

#### Scenario: Spellings are kept
- **WHEN** core runs `astro.read-header` over frames whose `IMAGETYP` is, in turn, `'LIGHT'`, `'Light Frame'` and `'light'`
- **THEN** the version's `astro.fits.frame-type` is, in turn, `LIGHT`, `Light Frame` and `light`

#### Scenario: A keyword on two cards
- **WHEN** core runs `astro.read-header` over a frame whose header gives `FILTER` `'Ha'` and, on a later card, `FILTER` `'OIII'`
- **THEN** the version's `astro.fits.filter` is `Ha`

### Requirement: A FITS text value is a quoted string

`astro.read-header` SHALL take a text fact's value from a card whose bytes
9 and 10 are `= `. After any spaces, the value SHALL start with a quote
(`'`) and end at the next quote that is not doubled. Inside it, two quotes
(`''`) SHALL stand for one quote, and a `/` SHALL be part of the value.
After the closing quote, the card SHALL hold only spaces, or spaces then a
`/` and a comment. `astro.read-header` SHALL remove the spaces at the
start and end of the string.

#### Scenario: Strings in the forms frames use
- **WHEN** core runs `astro.read-header` over frames whose `FILTER` value is, in turn, `'Ha'`, `'Ha      '`, `' Ha'`, `'L/R'`, `'O''Brien'` and `'Ha' / filter used`
- **THEN** the version's `astro.fits.filter` is, in turn, `Ha`, `Ha`, `Ha`, `L/R`, `O'Brien` and `Ha`

#### Scenario: A string with spaces inside
- **WHEN** core runs `astro.read-header` over a frame whose `OBJECT` value is `'  NGC  7000  '`
- **THEN** the version's `astro.fits.object` is `NGC  7000`, with both spaces between its words

### Requirement: A text value that cannot be used gives no value

A card without `= ` in bytes 9 and 10, a value that is not a quoted
string as "A FITS text value is a quoted string" says, a string that is
empty or holds only spaces, and a string that holds a byte outside
printable ASCII (0x20 to 0x7E) SHALL each give that fact no value. The
run SHALL still succeed with the width, height and other facts.

#### Scenario: Values that are not usable strings
- **WHEN** core runs `astro.read-header` over frames whose `FILTER` value is, in turn, `Ha` with no quotes, `''`, `'    '`, `'Ha` with no closing quote, `'Ha' x`, `T`, `42` and nothing but spaces
- **THEN** each run succeeds with the frame's width and height, and its version has no `astro.fits.filter` value

#### Scenario: A byte outside printable ASCII
- **WHEN** core runs `astro.read-header` over frames whose `OBJECT` string holds, in turn, the byte 0xE9, the byte 0x09 and the byte 0x7F between `M` and `31`
- **THEN** each run succeeds, and its version has no `astro.fits.object` value

#### Scenario: A card without its value marker
- **WHEN** core runs `astro.read-header` over a frame whose `INSTRUME` card has `INSTRUME 'ZWO'` with no `= ` in bytes 9 and 10
- **THEN** the run succeeds, and the version has no `astro.fits.camera` value

### Requirement: A FITS capture time is a date and time in UTC

`astro.read-header` SHALL read `DATE-OBS` as a quoted string, as "A FITS
text value is a quoted string" says. The string SHALL count as a capture
time only when it is `YYYY-MM-DDThh:mm:ss`, then optionally a `.` and one
or more digits, then optionally a `Z`, for a date and time that exists.
`astro.read-header` SHALL keep the first three digits of the fraction and
drop the rest, without rounding. It SHALL read the time as UTC and SHALL
ignore `TIMESYS`.

#### Scenario: Capture times in the forms frames use
- **WHEN** core runs `astro.read-header` over frames whose `DATE-OBS` value is, in turn, `'2026-12-19T21:04:33'`, `'2026-12-19T21:04:33.12'`, `'2026-12-19T21:04:33.123999'`, `'2026-12-19T21:04:33Z'` and `'2026-12-19T21:04:33.5Z'`
- **THEN** the version's `astro.fits.capture-time` is, in turn, 2026-12-19 21:04:33.000 UTC, 21:04:33.120, 21:04:33.123, 21:04:33.000 and 21:04:33.500 on that date

#### Scenario: Another time system is not converted
- **WHEN** core runs `astro.read-header` over a frame whose header gives `DATE-OBS` `'2026-12-19T21:04:33'` and `TIMESYS` `'TAI'`
- **THEN** the version's `astro.fits.capture-time` is 2026-12-19 21:04:33.000 UTC

#### Scenario: A leap day
- **WHEN** core runs `astro.read-header` over a frame whose `DATE-OBS` value is `'2024-02-29T00:00:00'`
- **THEN** the version's `astro.fits.capture-time` is 2024-02-29 00:00:00.000 UTC

### Requirement: A capture time that cannot be used gives no value

A `DATE-OBS` value that does not count as a capture time SHALL give
`astro.fits.capture-time` no value. The run SHALL still succeed with the
width, height and other facts.

#### Scenario: Values that are not capture times
- **WHEN** core runs `astro.read-header` over frames whose `DATE-OBS` value is, in turn, `'2026-12-19'`, `'19/12/26'`, `'2026-02-30T21:04:33'`, `'2026-12-19T25:00:00'`, `'2026-12-19T23:59:60'`, `'0000-01-01T00:00:00'`, `'2026-12-19 21:04:33'`, `'2026-12-19T21:04:33.'`, `'2026-12-19T21:04:33+01:00'`, `'2026-12-19T21:04:33z'` and `2026-12-19T21:04:33` with no quotes
- **THEN** each run succeeds with the frame's width and height, and its version has no `astro.fits.capture-time` value

### Requirement: Upload records a frame's capture facts

The processing goal of each new frame SHALL record its capture facts
through the `astro.read-header` run that records its width and height.
Frames uploaded before this change SHALL keep the facts they have.

#### Scenario: A frame's capture facts after upload
- **WHEN** Nova uploads `light.fits`, a frame of 8 by 8 pixels whose header gives `FILTER` `'Ha'`, `OBJECT` `'M 31'`, `IMAGETYP` `'Light Frame'`, `INSTRUME` `'ZWO ASI2600MM Pro'` and `DATE-OBS` `'2026-12-19T21:04:33.12'`, and its goal is carried out
- **THEN** its goal is `satisfied`
- **AND** reading that Asset returns, in this order, the facets `astro.fits.camera` with the label `Camera`, the type `text`, the value `"ZWO ASI2600MM Pro"` and an empty unit; `astro.fits.capture-time` with `Capture time`, `timestamp`, `"2026-12-19T21:04:33.120Z"` and an empty unit; `astro.fits.filter` with `Filter`, `text`, `"Ha"`; `astro.fits.frame-type` with `Frame type`, `text`, `"Light Frame"`; `astro.fits.object` with `Object`, `text`, `"M 31"`; then `image.file-size`, `image.height` 8 and `image.width` 8

#### Scenario: A frame with values that cannot be used
- **WHEN** Nova uploads `light.fits`, a frame of 8 by 8 pixels whose header gives `FILTER` `Ha` with no quotes, `DATE-OBS` `'19/12/26'` and `OBJECT` `'M 31'`, and its goal is carried out
- **THEN** its goal is `satisfied` with no message
- **AND** reading that Asset returns `astro.fits.object` `"M 31"`, `image.file-size`, `image.height` 8 and `image.width` 8, and no `astro.fits.filter` or `astro.fits.capture-time`

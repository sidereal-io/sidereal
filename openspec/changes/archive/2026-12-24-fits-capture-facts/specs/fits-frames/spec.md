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
- **AND** the only facet schemas the pack declares are `astro.fits.exposure-time`, `astro.fits.sensor-temperature`, `astro.fits.gain`, `astro.fits.offset`, `astro.fits.filter`, `astro.fits.object`, `astro.fits.frame-type`, `astro.fits.camera` and `astro.fits.capture-time`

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

## ADDED Requirements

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

## ADDED Requirements

### Requirement: The astro pack registers a header Operator for frames

The astro pack SHALL register a header Operator with the id
`astro.read-header`, separate from its file-size Operator. It SHALL accept
exactly `image/fits` and list exactly the image pack's facets `image.width`
and `image.height` as the facets it writes. The astro pack SHALL declare no
facet schema of its own for a width or a height.

#### Scenario: What the Operator accepts and writes
- **WHEN** the astro pack registers
- **THEN** `astro.read-header` accepts exactly `image/fits` and writes exactly `image.width` and `image.height`, and the pack declares no facet schema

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

## MODIFIED Requirements

### Requirement: Upload records a frame's file size

The processing goal of each new version SHALL run the astro pack's
file-size Operator over that version, after the image pack's file-size
Operator and before the image pack's header Operator, started by the
uploading administrator. For a frame, the image pack's Operators SHALL
count as done without a run. For a PNG, JPEG or TIFF, the astro pack's
file-size Operator SHALL count as done without a run.

#### Scenario: A frame's upload
- **WHEN** Nova uploads the sample frame as `m42.fits`, 5,760 bytes, the server answers 201, and its goal is carried out
- **THEN** reading that Asset returns the `media_type` `image/fits`, the `facets` `[{"name":"image.file-size","label":"File size","value":5760,"unit":"bytes"},{"name":"image.height","label":"Height","value":8,"unit":"pixels"},{"name":"image.width","label":"Width","value":8,"unit":"pixels"}]`, the `preview_url` `null` and the `processing` `satisfied`
- **AND** one operation run of the astro pack's file-size Operator and one of `astro.read-header` exist for its version, each with outcome `succeeded`, started by Nova
- **AND** no run of the image pack's file-size, header or preview Operator exists for its version

#### Scenario: A PNG's upload
- **WHEN** Nova uploads `nebula.png`, and its goal is carried out
- **THEN** no run of the astro pack's file-size Operator exists for its version, its `image.file-size` provenance names the image pack's file-size Operator, and its goal is `satisfied`

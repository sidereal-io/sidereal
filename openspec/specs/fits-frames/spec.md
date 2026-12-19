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
- **THEN** its file-size Operator accepts exactly `image/fits` and writes exactly `image.file-size`, and the pack declares no facet schema

### Requirement: Upload records a frame's file size

The processing goal of each new version SHALL run the astro pack's
file-size Operator over that version, after the image pack's file-size
Operator and before the image pack's header Operator, started by the
uploading administrator. For a frame, the image pack's Operators SHALL
count as done without a run, and the goal SHALL become `satisfied` when the
astro pack's file-size run succeeds. For a PNG, JPEG or TIFF, the astro
pack's file-size Operator SHALL count as done without a run.

#### Scenario: A frame's upload
- **WHEN** Nova uploads the sample frame as `m42.fits`, 5,760 bytes, the server answers 201, and its goal is carried out
- **THEN** reading that Asset returns the `media_type` `image/fits`, the `facets` `[{"name":"image.file-size","label":"File size","value":5760,"unit":"bytes"}]`, the `preview_url` `null` and the `processing` `satisfied`
- **AND** one operation run of the astro pack's file-size Operator exists for its version, with outcome `succeeded`, started by Nova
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

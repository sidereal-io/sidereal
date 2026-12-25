<!-- A frame is one FITS image file as the camera or a stacking program wrote it. A header card is one 80-character line of a FITS header. A preview is a derived Asset that holds a browser-ready image of one version. See openspec/glossary.md. -->

## ADDED Requirements

### Requirement: The astro pack registers a preview Operator

The astro pack SHALL register an Operator with the id `astro.make-preview`,
separate from its file-size and header Operators. It SHALL declare that it
makes previews, SHALL list no facets, and SHALL accept exactly the media
type `image/fits`. Each successful run SHALL propose one preview of kind
`image` and media type `image/jpeg`.

#### Scenario: The preview Operator's registration
- **WHEN** the astro pack registers
- **THEN** the Registry holds the Operator `astro.make-preview`, which makes previews, lists no facets and accepts exactly `image/fits`

#### Scenario: The sample frame's preview
- **WHEN** core runs `astro.make-preview` over a stored version of the sample frame `mono-16-8x8.fits`
- **THEN** its run is `succeeded`, and the version's preview is a derived Asset of kind `image` whose version has the media type `image/jpeg`

### Requirement: A frame's preview is a grayscale JPEG of its whole first image

A frame's preview SHALL be an 8-bit baseline JPEG with one color
component, written at quality 90. Its width SHALL be the frame's `NAXIS1`
and its height the frame's `NAXIS2`, in pixels. It SHALL hold the whole
first image, uncropped and unscaled.

#### Scenario: The sample frame keeps its size
- **WHEN** core runs `astro.make-preview` over a stored version of `mono-16-8x8.fits`
- **THEN** its preview decodes as a JPEG of 8 by 8 pixels with one color component

#### Scenario: A frame wider than it is tall
- **WHEN** core runs `astro.make-preview` over a stored 16-bit frame whose header gives `NAXIS1` 12 and `NAXIS2` 4
- **THEN** its preview decodes as a JPEG of 12 by 4 pixels

### Requirement: The preview Operator decodes the first image of a 16-bit mono frame

The preview Operator SHALL decode a frame whose primary header gives
`BITPIX` 16 and `NAXIS` 2. Its decoder, which runs in the preview helper,
SHALL read the pixel data that starts at the first 2,880-byte block after
the block that holds the `END` card, as `NAXIS1` × `NAXIS2` big-endian
signed 16-bit samples, row by row. The decoder SHALL read no byte after
the last sample: a later image, a table or missing padding at the end of
the last block SHALL NOT change the preview.

#### Scenario: A frame followed by an extension
- **WHEN** core runs `astro.make-preview` over a stored version of `mono-16-8x8.fits` with a second header and data unit of 4 by 4 pixels appended
- **THEN** its run is `succeeded` and its preview decodes as a JPEG of 8 by 8 pixels

#### Scenario: A frame whose last block has no padding
- **WHEN** core runs `astro.make-preview` over the first 3,008 bytes of `mono-16-8x8.fits`, which end at its last sample
- **THEN** its run is `succeeded` and its preview decodes as a JPEG of 8 by 8 pixels

#### Scenario: A header of two blocks
- **WHEN** core runs `astro.make-preview` over a stored 16-bit frame of 8 by 8 pixels whose `END` card is in its second header block
- **THEN** its run is `succeeded`, and its preview's pixels decode within 8 of the shown values of the samples in its third block

### Requirement: Frame values are scaled to 8 bits with no brightening

The preview Operator SHALL turn each stored sample `s` into the physical
value `v = BZERO + BSCALE × s`. When the header has no `BZERO` card,
`BZERO` SHALL be 0. When it has no `BSCALE` card, `BSCALE` SHALL be 1. It SHALL take `v` below 0 as 0 and `v` above
65,535 as 65,535, and SHALL show `v × 255 / 65,535`, rounded to the
nearest whole number. It SHALL apply no other change of brightness or
contrast, so a frame with `BZERO` 32768 shows as a 16-bit TIFF does.

#### Scenario: The sample frame, which has no BZERO
- **WHEN** core runs `astro.make-preview` over a stored version of `mono-16-8x8.fits`, whose samples at column and row (0, 0), (7, 0) and (7, 7) are 0, 1,792 and 16,128
- **THEN** its preview's pixels at those places decode within 8 of 0, 7 and 63

#### Scenario: A frame with BZERO 32768
- **WHEN** core runs `astro.make-preview` over a stored version of `mono-16-bzero-8x8.fits`, whose physical values at (0, 0), (0, 7) and (7, 7) are 0, 58,240 and 65,520
- **THEN** its preview's pixels at those places decode within 8 of 0, 227 and 255

#### Scenario: A frame with BSCALE 2
- **WHEN** core runs `astro.make-preview` over a stored 16-bit frame with `BZERO` 0 and `BSCALE` 2 whose stored samples are 0, 16,384 and 32,767
- **THEN** its preview's pixels decode within 8 of 0, 128 and 255

#### Scenario: Negative values show black
- **WHEN** core runs `astro.make-preview` over a stored 16-bit frame with no `BZERO` card whose stored samples are -32,768, -100 and 0
- **THEN** each of its preview's pixels decodes within 8 of 0

#### Scenario: Unstretched data stays dark
- **WHEN** core runs `astro.make-preview` over a stored 16-bit frame with `BZERO` 32768 whose every physical value is at most 1,000
- **THEN** every pixel of its preview decodes within 8 of 4 or below

### Requirement: A BLANK pixel shows black

When a frame's header has a `BLANK` card, the preview Operator SHALL show
each stored sample equal to its value as 0, before it applies `BZERO` and
`BSCALE`.

#### Scenario: A BLANK pixel shows black
- **WHEN** core runs `astro.make-preview` over a stored 16-bit frame with `BZERO` 32768 and `BLANK` -1 whose stored samples are -1 and 32,767
- **THEN** its preview's pixels decode within 8 of 0 and 255

### Requirement: A frame's ROWORDER card decides which row shows at the top

When the value of a frame's `ROWORDER` card is the string `BOTTOM-UP`, the
preview SHALL show the first stored row at the bottom. When the value is
`TOP-DOWN`, any other value, or the header has no `ROWORDER` card, the
preview SHALL show the first stored row at the top. The preview Operator
SHALL NOT flip or turn the image in any other way.

#### Scenario: No ROWORDER card
- **WHEN** core runs `astro.make-preview` over a stored version of `mono-16-8x8.fits`, which has no `ROWORDER` card
- **THEN** its preview's top-left pixel decodes within 8 of 0, and its bottom-left pixel within 8 of 56

#### Scenario: A bottom-up frame
- **WHEN** core runs `astro.make-preview` over a stored version of `mono-16-8x8.fits` with a `ROWORDER` card of `'BOTTOM-UP'` added before its `END` card
- **THEN** its preview's top-left pixel decodes within 8 of 56, and its bottom-left pixel within 8 of 0

#### Scenario: A top-down frame
- **WHEN** core runs `astro.make-preview` over a stored version of `mono-16-bzero-8x8.fits`, whose `ROWORDER` card is `'TOP-DOWN'`
- **THEN** its preview's top-left pixel decodes within 8 of 0, and its bottom-left pixel within 8 of 227

### Requirement: A frame of another type fails the preview run

When a frame's `BITPIX` and `NAXIS` are whole numbers but `BITPIX` is not
16 or `NAXIS` is not 2, the preview's decoder SHALL decode no pixel. Core
SHALL record its run `failed` with the reason
`the FITS image type is not supported`, and commit no Asset. This reason
SHALL win over the damaged-frame reason when other cards are also
damaged.

#### Scenario: A 32-bit decimal frame
- **WHEN** core runs `astro.make-preview` over a stored frame whose header gives `BITPIX` -32 and `NAXIS` 2
- **THEN** its run is `failed` with the reason `the FITS image type is not supported`
- **AND** the version has no preview

#### Scenario: An 8-bit frame
- **WHEN** core runs `astro.make-preview` over a stored frame whose header gives `BITPIX` 8 and `NAXIS` 2
- **THEN** its run is `failed` with the reason `the FITS image type is not supported`

#### Scenario: A frame with a third axis
- **WHEN** core runs `astro.make-preview` over a stored 16-bit frame whose header gives `NAXIS` 3, once with `NAXIS3` 1 and once with `NAXIS3` 3
- **THEN** each run is `failed` with the reason `the FITS image type is not supported`

#### Scenario: A primary header with no image
- **WHEN** core runs `astro.make-preview` over a stored file whose primary header gives `BITPIX` 8 and `NAXIS` 0, as a tile-compressed file's does
- **THEN** its run is `failed` with the reason `the FITS image type is not supported`

### Requirement: A damaged frame fails the preview run

Core SHALL record a preview run `failed` with the reason
`the FITS image could not be decoded`, and commit no Asset, when the bytes
end before an `END` card or before the last sample; when `BITPIX`,
`NAXIS`, `NAXIS1` or `NAXIS2` has no card or no whole-number value; when
`NAXIS1` or `NAXIS2` is less than 1; or when a `BZERO` or `BSCALE` value
is not a decimal number, or a `BLANK` value not a whole number.

#### Scenario: A frame cut off inside its pixels
- **WHEN** core runs `astro.make-preview` over the first 3,000 bytes of `mono-16-8x8.fits`, which stop 8 bytes before the end of its last sample
- **THEN** its run is `failed` with the reason `the FITS image could not be decoded`
- **AND** the version has no preview

#### Scenario: No END card
- **WHEN** core runs `astro.make-preview` over a stored version that holds the first five cards of `mono-16-8x8.fits` and spaces to the end of its first block, and nothing after
- **THEN** its run is `failed` with the reason `the FITS image could not be decoded`

#### Scenario: A missing axis length
- **WHEN** core runs `astro.make-preview` over a stored 16-bit frame whose header has no `NAXIS2` card
- **THEN** its run is `failed` with the reason `the FITS image could not be decoded`

#### Scenario: A BZERO that is not a number
- **WHEN** core runs `astro.make-preview` over a stored 16-bit frame whose `BZERO` card's value is `'32768'`, a string
- **THEN** its run is `failed` with the reason `the FITS image could not be decoded`

#### Scenario: An unsupported type with a damaged axis
- **WHEN** core runs `astro.make-preview` over a stored frame whose header gives `BITPIX` -32, `NAXIS` 2 and no `NAXIS2` card
- **THEN** its run is `failed` with the reason `the FITS image type is not supported`

### Requirement: A failed read of a frame fails the preview run

When a read of a frame's stored file fails, core SHALL record the preview
run `failed` with the reason `the stored file could not be read`, and
commit no Asset.

#### Scenario: The stored file cannot be read
- **WHEN** core runs `astro.make-preview` over a stored version of `mono-16-8x8.fits` and a read of its stored file fails
- **THEN** its run is `failed` with the reason `the stored file could not be read`
- **AND** the version has no preview

### Requirement: A frame's preview sides fit a JPEG

A frame's preview SHALL have at most 65,500 pixels on each side. For a
wider or taller frame, the preview's decoder SHALL decode no pixel, and
core SHALL record its run `failed` with the reason
`the image is wider or taller than a browser-ready JPEG can hold`. This
check SHALL come before the memory limit.

#### Scenario: A frame wider than a JPEG can hold
- **WHEN** core runs `astro.make-preview` over a stored file that holds only the header of a 16-bit frame of 65,501 by 1 pixels
- **THEN** its run is `failed` with the reason `the image is wider or taller than a browser-ready JPEG can hold`

### Requirement: A frame's preview decode needs at most 512 MiB

The preview Operator SHALL limit each decode of a frame to 512 MiB
(536,870,912 bytes). When the preview's pixels, `NAXIS1` × `NAXIS2`
bytes, do not fit, the preview's decoder SHALL stop before it reads any
pixel data, and core SHALL record the run `failed` with the reason
`the image needs more than 512 MiB to decode`.

#### Scenario: A frame over the memory limit
- **WHEN** core runs `astro.make-preview` over a stored file that holds only the header of a 16-bit frame of 30,000 by 20,000 pixels (600,000,000 bytes of preview pixels)
- **THEN** its run is `failed` with the reason `the image needs more than 512 MiB to decode`

### Requirement: Frame previews and image previews share one slot

The preview runs of the astro pack and of the image pack SHALL run one at
a time, through one preview slot, and each SHALL have the two-minute time
limit of image previews.

#### Scenario: An image's preview waits for a frame's preview
- **WHEN** core runs `image.make-preview` over a stored PNG version while a run of `astro.make-preview` holds the preview slot
- **THEN** the PNG's run begins to copy its input only after the frame's run has released the slot

#### Scenario: A stalled frame decode
- **WHEN** the decoder of a frame's preview is still alive two minutes after its run took the preview slot
- **THEN** core records the run `failed` with the reason `the preview decoder timed out`

### Requirement: Upload makes a frame's preview

The processing goal of each new version SHALL run `astro.make-preview` over
that version, after the image pack's preview Operator, started by the
uploading administrator. For a PNG, JPEG or TIFF, `astro.make-preview`
SHALL count as done without a run. The library, the asset page and the
image viewer SHALL show a frame's preview as they show any other preview.

#### Scenario: A frame's preview after upload
- **WHEN** Nova uploads the sample frame as `m42.fits`, and its goal is carried out
- **THEN** the library list's entry for `m42.fits` has the `preview_url` `/api/assets/<id>/preview`
- **AND** a request for that URL answers 200 with the content type `image/jpeg` and a JPEG of 8 by 8 pixels
- **AND** one operation run of `astro.make-preview` exists for its version, with outcome `succeeded`, started by Nova

#### Scenario: A frame of another type after upload
- **WHEN** Nova uploads `float.fits`, a frame whose header gives `BITPIX` -32, `NAXIS` 2, `NAXIS1` 8 and `NAXIS2` 8, and its goal is carried out
- **THEN** the upload answers 201, and the goal is `needs_attention` with the one message `the FITS image type is not supported`
- **AND** reading the Asset returns `image.width` 8, `image.height` 8 and the `preview_url` `null`

#### Scenario: A PNG's upload
- **WHEN** Nova uploads `nebula.png`, and its goal is carried out
- **THEN** no run of `astro.make-preview` exists for its version, and its preview comes from a run of `image.make-preview`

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
- **THEN** reading that Asset returns the `media_type` `image/fits`, the `facets` `[{"name":"image.file-size","label":"File size","type":"count","value":5760,"unit":"bytes"},{"name":"image.height","label":"Height","type":"count","value":8,"unit":"pixels"},{"name":"image.width","label":"Width","type":"count","value":8,"unit":"pixels"}]`, the `preview_url` `/api/assets/<id>/preview` and the `processing` `satisfied`
- **AND** one operation run each of the astro pack's file-size Operator, `astro.read-header` and `astro.make-preview` exists for its version, each with outcome `succeeded`, started by Nova
- **AND** no run of the image pack's file-size, header or preview Operator exists for its version

#### Scenario: A PNG's upload
- **WHEN** Nova uploads `nebula.png`, and its goal is carried out
- **THEN** no run of the astro pack's file-size Operator exists for its version, its `image.file-size` provenance names the image pack's file-size Operator, and its goal is `satisfied`

### Requirement: Each sample frame is described beside it

The astro pack's test fixtures folder, `server/crates/packs/astro/tests/fixtures/`,
SHALL hold a `README.md` that lists every other file in the folder and
says how each was made, precisely enough for a person to make it again.
The folder SHALL hold the synthetic sample frames `mono-16-8x8.fits`,
with no `BZERO` card, and `mono-16-bzero-8x8.fits`, an unsigned 16-bit
frame as capture programs write one.

#### Scenario: Every fixture is described
- **WHEN** a test lists the files in `server/crates/packs/astro/tests/fixtures/`
- **THEN** `README.md` names each file in the folder other than itself

#### Scenario: The first sample frame
- **WHEN** a test reads `mono-16-8x8.fits`
- **THEN** it is 5,760 bytes long, its header cards give `BITPIX` 16, `NAXIS` 2, `NAXIS1` 8 and `NAXIS2` 8, and the `astro.fits` Source accepts it

#### Scenario: The unsigned sample frame
- **WHEN** a test reads `mono-16-bzero-8x8.fits`
- **THEN** it is 5,760 bytes long, its header cards give `BITPIX` 16, `NAXIS` 2, `NAXIS1` 8, `NAXIS2` 8, `BZERO` 32768, `BSCALE` 1 and `ROWORDER` `'TOP-DOWN'`, the physical value at column `x` and row `y` is `1,040 × (8y + x)`, and the `astro.fits` Source accepts it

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
- **THEN** the upload answers 201, the goal is `needs_attention` with the two messages `the FITS header could not be read` and `the FITS image type is not supported`, in that order
- **AND** reading the Asset returns its `image.file-size` and no `image.width` or `image.height`

#### Scenario: A PNG's upload
- **WHEN** Nova uploads `nebula.png`, and its goal is carried out
- **THEN** no run of `astro.read-header` exists for its version, and its `image.width` provenance names `image.read-header`

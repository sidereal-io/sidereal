## MODIFIED Requirements

### Requirement: Manual upload executes a registered Source

Manual upload SHALL execute Sources from the public Registry, in turn.
Each Source SHALL
recognise its formats through mediated access to the candidate's bytes and
propose an Asset through a run-scoped Asset context. The contract SHALL give
a Source no database handle, writable store path, or authority to mint
persisted identities or set a trusted content hash. Upload SHALL create no
Asset when every Source refuses the candidate or a Source fails.

#### Scenario: Registered implementation is invoked
- **WHEN** a host registers a test Source through the same public contract and executes an upload through it
- **THEN** that Source observes the candidate through the context and its accepted proposal reaches core's ingest path
- **AND** the persisted provenance names the executing Source

#### Scenario: Source refuses a candidate
- **WHEN** every registered Source returns a refusal
- **THEN** no Asset or Asset version is committed


### Requirement: Image recognition uses the bytes

The manual-upload Source SHALL accept recognized PNG, JPEG or TIFF bytes
regardless of filename extension or client media type. A TIFF is recognized
by the first four bytes of a classic TIFF or a BigTIFF, in either byte
order. Its media type SHALL be `image/tiff`. The Source SHALL refuse an
unrecognized format, before any Asset is created, with the reason
`only PNG, JPEG and TIFF images are supported`. Recognition SHALL NOT
require full image decoding.

#### Scenario: Misleading extension
- **WHEN** Nova uploads recognized PNG bytes with filename `nebula.txt` and client type `text/plain`
- **THEN** the upload is accepted with PNG format

#### Scenario: A TIFF in each layout
- **WHEN** Nova uploads four files that start with `II*` and a zero byte, `MM`, a zero byte and `*`, `II+` and a zero byte, and `MM`, a zero byte and `+`
- **THEN** each upload is accepted, and each Asset's original has the media type `image/tiff`

#### Scenario: The image pack's own refusal
- **WHEN** a host runs the manual-upload Source over GIF bytes
- **THEN** the Source refuses them with the reason `only PNG, JPEG and TIFF images are supported`

#### Scenario: Unsupported bytes
- **WHEN** Nova uploads GIF, SVG, empty bytes, plain text named `nebula.tif` and plain text named `m42.fits` to the production server
- **THEN** each response is 415 with the `error` `unsupported format: only PNG, JPEG, TIFF and FITS files are supported` and the `reason` `only PNG, JPEG, TIFF and FITS files are supported`, and creates no Asset

#### Scenario: Recognizable but damaged image
- **WHEN** a candidate has a recognized PNG, JPEG or TIFF signature but cannot fully decode
- **THEN** recognition alone does not refuse the upload

### Requirement: The Library shows each image through its preview

The Library SHALL show each image from its `preview_url`. When an image's
`preview_url` is `null` and its `media_type` is `image/fits`, the Library
SHALL show the text `No preview yet.` in the image's place, and SHALL NOT
request its original. When an image's `preview_url` is `null` and its
`media_type` is any other, the Library SHALL show it from its
`original_url`. When the browser cannot show that image, "An image that
cannot display keeps its name" applies.

#### Scenario: A TIFF in the Library
- **WHEN** the library holds `m42.tif`, whose preview run succeeded
- **THEN** the Library shows its image from `/api/assets/<id>/preview` and its name `m42.tif`

#### Scenario: A PNG saved before this change
- **WHEN** the library holds `nebula.png`, saved before this change, whose `preview_url` is `null`
- **THEN** the Library shows its image from `/api/assets/<id>/original`

#### Scenario: A frame with no preview
- **WHEN** the library holds `m42.fits`, whose `media_type` is `image/fits`, whose `preview_url` is `null` and whose `processing` is `satisfied`
- **THEN** the Library shows `No preview yet.` in its image's place, the name `m42.fits` and `Done` under it, and makes no request to `/api/assets/<id>/original`
- **AND** the card is a link to the asset page of `m42.fits`

#### Scenario: A frame's preview arrives
- **WHEN** the Library lists `m42.fits` with `media_type` `image/fits` and `preview_url` `null`, and an Asset message for it then arrives with `preview_url` `/api/assets/<id>/preview`
- **THEN** the Library shows its image from `/api/assets/<id>/preview` and no longer shows `No preview yet.`

#### Scenario: A TIFF with no preview still loads its original
- **WHEN** the library holds `m42.tif`, whose `media_type` is `image/tiff` and whose `preview_url` is `null`
- **THEN** the Library shows its image from `/api/assets/<id>/original`, not `No preview yet.`

#### Scenario: A preview arrives after the original failed to show
- **WHEN** the Library lists `m42.tif` with `preview_url` `null`, its original fails to show, and a later list gives it `/api/assets/<id>/preview`
- **THEN** the Library shows its image from `/api/assets/<id>/preview`

#### Scenario: A TIFF whose preview run failed
- **WHEN** the library holds `cmyk.tif`, whose preview run failed, and the browser cannot show its original
- **THEN** the Library shows the name `cmyk.tif` beside `This image could not be displayed.`

#### Scenario: A preview address from elsewhere
- **WHEN** the list gives an Asset a `preview_url` other than `/api/assets/<id>/preview` for that Asset's own id, or a value that is neither text nor `null`
- **THEN** the Library treats the list as not valid, and shows its library error and Retry control

## ADDED Requirements

### Requirement: Upload offers the file to each Source in turn

Upload SHALL offer the candidate to each Source in the Registry, one at a
time, in the order the Sources registered. A Source that refuses the
candidate, or says it cannot run yet, SHALL pass it on to the next Source.
The first Source that proposes an Asset SHALL decide it, and no later
Source SHALL run. A Source that fails SHALL end the upload with 503, and no
later Source SHALL run. The production Registry SHALL register the image
pack's Sources before the astro pack's.

#### Scenario: A refusal passes the file on
- **WHEN** a host registers a test Source that refuses every file, then a test Source that accepts every file, and Nova uploads `nebula.png`
- **THEN** the server answers 201, and the version's provenance names the second Source

#### Scenario: The first Source that accepts decides
- **WHEN** a host registers two test Sources that each accept every file, and Nova uploads `nebula.png`
- **THEN** the server answers 201, the version's provenance names the first Source, and the second Source did not run

#### Scenario: A Source that fails stops the upload
- **WHEN** a host registers a test Source that fails on every file, then a test Source that accepts every file, and Nova uploads `nebula.png`
- **THEN** the server answers 503 with `the upload could not be saved; try again later`, the second Source did not run, and no Asset is committed

#### Scenario: A Source that cannot run yet is passed over
- **WHEN** a host registers a test Source that says it cannot run yet, then a test Source that accepts every file, and Nova uploads `nebula.png`
- **THEN** the server answers 201, and the version's provenance names the second Source

#### Scenario: Each file reaches the pack that recognises it
- **WHEN** Nova uploads `nebula.png` and the sample frame `m42.fits` to the production server
- **THEN** both uploads answer 201, the provenance of `nebula.png` names `image.manual-upload`, and the provenance of `m42.fits` names `astro.fits`

### Requirement: A Source names the formats it recognises

Each Source SHALL name, through the public contract, the formats it
recognises, as short names such as `PNG`, in the order it prefers, or name
none. The Registry SHALL refuse a pack with a Source that
names a format that is empty or holds a control character, with an error
that names the Source, and SHALL add nothing from that pack. The image
pack's manual-upload Source SHALL name exactly `PNG`, `JPEG` and `TIFF`, in
that order.

#### Scenario: The image pack registers
- **WHEN** the image pack registers
- **THEN** its manual-upload Source names exactly `PNG`, `JPEG` and `TIFF`, in that order

#### Scenario: An empty format name
- **WHEN** a test pack registers a Source that names the formats `PNG` and an empty name
- **THEN** the Registry refuses the pack with an error that names the Source, and adds nothing from it

#### Scenario: A format name with a control character
- **WHEN** a test pack registers a Source that names the format `PNG` followed by a line break
- **THEN** the Registry refuses the pack with an error that names the Source, and adds nothing from it

### Requirement: A refused upload names every format the Sources recognise

When no registered Source accepts a file, the upload SHALL answer 415 with
a JSON body whose `reason` is `only <formats> files are supported` and
whose `error` is `unsupported format: ` followed by that reason. `<formats>`
lists every format name the registered Sources give, as "The refusal lists
each format once, in order" says. When no Source names a format, the
reason SHALL be `no file format is supported`. A Source's own refusal
reason SHALL NOT reach the answer.

#### Scenario: The production server
- **WHEN** Nova uploads a GIF to the production server
- **THEN** the response is 415 with the `error` `unsupported format: only PNG, JPEG, TIFF and FITS files are supported` and the `reason` `only PNG, JPEG, TIFF and FITS files are supported`, and creates no Asset

#### Scenario: One Source with one format
- **WHEN** a host registers only a test Source that names the format `FITS` and refuses every file with the reason `not today`, and Nova uploads a PNG
- **THEN** the response is 415 with the `error` `unsupported format: only FITS files are supported` and the `reason` `only FITS files are supported`

#### Scenario: No Source names a format
- **WHEN** a host registers only a test Source that names no format and refuses every file, and Nova uploads a PNG
- **THEN** the response is 415 with the `error` `unsupported format: no file format is supported` and the `reason` `no file format is supported`

### Requirement: The Library needs each entry's media type

A list entry and an Asset message's entry SHALL count as valid only when
their `media_type` is text that is not empty. A list that holds an entry
whose `media_type` is missing, empty or not text SHALL be not valid, so the
Library shows its library error and Retry control. An Asset message whose
entry has no valid `media_type` SHALL be ignored, as "The Library keeps or
ignores the messages it cannot apply" says.

#### Scenario: A list entry with no media type
- **WHEN** the list gives `nebula.png` with no `media_type`
- **THEN** the Library shows its library error and Retry control

#### Scenario: A message with an empty media type
- **WHEN** the Library lists `nebula.png` as `pending`, and an Asset message for it arrives with `processing` `satisfied` and `media_type` `""`
- **THEN** the Library still shows `Pending` under `nebula.png`, and shows no library error

### Requirement: The refusal lists each format once, in order

The refusal's `<formats>` SHALL list the format names in the order the
Sources registered and, within one Source, in that Source's order. A name
that an earlier Source already gave SHALL appear only once. Two names SHALL
be joined by ` and `; three or more SHALL be joined by `, ` with ` and `
before the last.

#### Scenario: Two Sources name the same format
- **WHEN** a host registers a test Source that names `PNG` and `JPEG`, then a test Source that names `JPEG`, and both refuse every file
- **THEN** a refused upload's `reason` is `only PNG and JPEG files are supported`

#### Scenario: Three names
- **WHEN** a host registers a test Source that names `PNG`, then a test Source that names `JPEG` and `FITS`, and both refuse every file
- **THEN** a refused upload's `reason` is `only PNG, JPEG and FITS files are supported`

## REMOVED Requirements

### Requirement: A refused upload carries the Source's reason

**Reason**: Upload now offers a file to every registered Source. One
Source's reason would name only that Source's formats, such as
`only PNG, JPEG and TIFF images are supported`, while FITS is accepted too.

**Migration**: "A refused upload names every format the Sources recognise"
replaces it. The 415 body keeps its `error` and `reason` fields; only the
reason's text changes. A Source that wants its formats in that reason names
them through the contract's new format list.

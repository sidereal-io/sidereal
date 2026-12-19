<!-- Plain language: Lead with the problem and resulting behavior. Give a reader enough context to decide whether the scope solves that problem. Keep the required headings. -->

## Why

Nova cannot bring a FITS frame into Sidereal: the upload route runs only the
image pack's Source, which refuses every file that is not PNG, JPEG or TIFF.
Every other story of the "Inspect an astronomy frame" epic (#357) needs a
frame in the library first, so this walking skeleton comes first.

## What Changes

- **Upload tries every Source.** The upload route offers the file to each
  registered Source in registration order. A Source that refuses passes the
  file on to the next; the first that proposes an Asset wins (D1). The image
  pack registers before the astro pack.
- **One refusal names every format.** When every Source refuses, Nova sees
  `only PNG, JPEG, TIFF and FITS files are supported` (D8). The sentence is
  built from the formats each Source names, so a Source declares its format
  names through `plugin-abi`. **BREAKING** for the plugin contract, which is
  unfrozen until M2: the `Source` trait gains a method and `ABI_VERSION`
  moves to `4`.
- **The `astro.fits` Source recognises a frame.** The stub becomes a Source
  that recognises a FITS file by its first 30 bytes, which open the first
  header card: `SIMPLE  = ` and then the value `T` among spaces. It proposes
  an Asset with media type `image/fits` (D2, D3). It reads no other header
  value (D5).
- **The astro pack records a frame's file size.** A new astro pack
  Operator that accepts `image/fits` writes the image pack's existing facet
  `image.file-size`, so a frame's size has the same name as every other
  file's (ADR-008). The `processed` goal runs it after the image pack's
  file-size Operator (D14). A frame's goal reaches `satisfied`, because
  Operators that do not accept `image/fits` count as done (D9). The image
  pack's file-size, header and preview Operators, and the requirements that
  describe them, now apply to PNG, JPEG and TIFF only.
- **The list entry carries `media_type`.** `GET /api/assets`, the upload's
  201 and 409 answers and every Asset message on the events socket add the
  current version's `media_type` (D13). **BREAKING** for the asset-library
  rule that kept it out of those answers; no client outside `web/` reads
  them.
- **The asset page names the format `FITS`** for `image/fits` (D4), and
  shows the frame's `File size` line from its facet (D6).
- **A frame with no preview shows `No preview yet.`** in the picture's place,
  on the library card and the asset page. The browser never fetches its
  original. Only `image/fits` gets this placeholder; PNG, JPEG and TIFF keep
  today's behaviour (D7, D12).
- **A first sample frame** is committed in
  `server/crates/packs/astro/tests/fixtures/`: a synthetic 8 by 8, 16-bit
  frame of a few KiB, with a README that says exactly how it was made (D10).
- **`DESIGN.md`** adds `FITS` to the format names and describes the
  `No preview yet.` placeholder, in the Library and asset page sections.

## Capabilities

### New Capabilities

- `fits-frames`: how the astro pack brings a FITS frame into the library:
  recognition by the first header card, the `image/fits` media type, the
  Operator that records a frame's `image.file-size`, and the sample frames
  that every FITS story tests against. Later stories of #357 add header facts and
  previews here.

### Modified Capabilities

- `image-upload`: upload offers the file to each registered Source in
  order, rather than to one; a Source names its formats; the refusal for a
  file no Source takes names every format, `only PNG, JPEG, TIFF and FITS
  files are supported`; the 409 answer's entry holds `media_type`; the image
  pack's file-size, header and preview runs apply to PNG, JPEG and TIFF; the
  Library shows `No preview yet.` for a frame with no preview, and reads
  `media_type` from each list entry and Asset message.
- `asset-library`: a list entry, the upload answer and an Asset message hold
  `media_type`; the rule that they must not is removed.
- `asset-page`: `image/fits` shows as `FITS`; a frame with no preview shows
  `No preview yet.` in the image's place and does not load its original.
- `processing-goals`: the `processed` goal names the file-size Operators of
  both packs, then the header and preview Operators, and runs only those
  that accept the version.

## Impact

- **`plugin-abi`** (`server/crates/plugin-abi/src/lib.rs`): the `Source`
  trait gains a way to name its formats; the Registry records them when a
  Source registers, checks them when a pack registers, and gains a call that
  runs each Source in turn; `ABI_VERSION` becomes `4`. Every `Source` in the
  workspace, test Sources included, follows the change.
- **`core`** (`server/crates/core/src/ingest.rs`): ingest no longer takes
  one Source id; it runs the Registry's Sources in turn and maps an
  all-refused result to the combined reason.
- **`packs/astro`** (`server/crates/packs/astro/`): the FITS Source, the
  file-size Operator, the fixture and its README, and tests. It declares no
  facet, and still depends on `plugin-abi` only.
- **`packs/image`**: `ManualUpload` names its formats. Its own refusal
  reason stays, but the upload no longer shows it on its own.
- **`server`** (`server/crates/server/src/assets.rs`): registration order,
  the `processed` goal's Operator list, `media_type` in `entry()`, and the
  upload's call to ingest. The 415 body keeps its shape.
- **`web/`**: `entry.ts` (parse `media_type`), `Library.tsx` and
  `AssetPage.tsx` (the `FITS` name and the placeholder), their tests and
  stylesheets. No new token is expected.
- **`DESIGN.md`**: the format names and the placeholder rule.
- **Database**: no migration and no new facet schema.

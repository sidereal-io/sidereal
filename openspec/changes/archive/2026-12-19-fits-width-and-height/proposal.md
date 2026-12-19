## Why

Nova can upload a FITS frame, but its asset page shows only its format and
file size. Every PNG, JPEG and TIFF also shows its width and height, so a
frame looks less known than a phone snapshot. This story also adds the
Operator that reads a frame's header, which every later header story
extends, so the header is read once.

## What Changes

- The astro pack registers a header Operator, `astro.read-header`. It
  accepts only `image/fits`, reads the frame's primary header and proposes
  `image.width` from `NAXIS1` and `image.height` from `NAXIS2` (D1, D5).
- The Operator lists `image.width` and `image.height` in its own `writes()`
  list, as the astro file-size Operator does for `image.file-size`. The
  image pack still owns both schemas. No grant mechanism, no `plugin-abi`
  change and no ADR (D4).
- A header that is malformed or unreadable fails the run with
  `the FITS header could not be read`. A failed read of the stored bytes
  fails it with `the stored file could not be read` (D6). Specific reasons
  are #607's.
- The `processed` goal runs `astro.read-header` on every new original, after
  the image pack's header Operator and before the preview Operator (D2).
- The asset page shows a frame's `Height` and `Width` lines as it does for a
  PNG. The web code does not change (D3).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `fits-frames`: adds the astro header Operator, what it reads and how it
  fails; a frame's upload now records its width and height as well as its
  file size.
- `processing-goals`: the `processed` goal names `astro.read-header`, and a
  frame's goal runs it.
- `asset-page`: a frame's page lists `Height` and `Width` after `File size`.

## Impact

- `server/crates/packs/astro/src/`: a new FITS header reader and the
  `astro.read-header` Operator; `lib.rs` registers it.
- `server/crates/packs/astro/tests/`: tests of the Operator through the
  public contract.
- `server/crates/server/src/assets.rs`: the `processed` goal's Operator
  list, and a check that the astro pack's facet names match the image
  pack's.
- `server/crates/server/tests/assets.rs`: a frame's upload records its
  width and height.
- `web/src/AssetPage.test.tsx`: the frame fixture carries the two facets.
- No API, database, dependency or `plugin-abi` change.

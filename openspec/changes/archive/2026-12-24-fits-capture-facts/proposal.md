## Why

Nova sorts and groups frames by filter, object, frame type, camera and
capture time. The headers hold all five, but Sidereal shows none of them,
and later work, such as grouping frames into sessions, needs them. A facet
can hold only a count or a decimal today, so `FILTER = 'Ha'` and
`DATE-OBS = '2026-12-19T21:04:33.12'` have nowhere to go. This story adds
a text type and a timestamp type, end to end, on the path #602 made for
decimals.

## What Changes

- **A text facet value type.** `plugin-abi` adds a text type and a text
  value. Core accepts a text value of 1 to 256 characters with no control
  characters, from any Operator, and refuses any other text value: the
  run fails and stores nothing. Core never shortens a value (D3). This is
  the bound that stops a hostile header from storing or showing unbounded
  text.
- **A timestamp facet value type.** `plugin-abi` adds a timestamp type and
  a timestamp value: a UTC instant with millisecond precision, from year 1
  to year 9999 (D5). Both new types change the public plugin contract, so
  its version goes up. Core stores both in the existing JSONB value column
  with no migration, and reads them back.
- **The asset read returns the new types.** An entry in the `facets` array
  of `GET /api/assets/{id}` can have the `type` `text`, with a JSON string
  value, or `timestamp`, with RFC 3339 UTC text that ends in `Z`, such as
  `2026-12-19T21:04:33.120Z` (D5).
- **Five astro facets.** The astro pack declares `astro.fits.filter`,
  `astro.fits.object`, `astro.fits.frame-type` and `astro.fits.camera`, all
  text, and `astro.fits.capture-time`, a timestamp. Each has an empty unit,
  describes the Asset version and is at schema version 1 (D2).
- **The header Operator reads them.** In the run that reads the width,
  height and exposure facts, `astro.read-header` also proposes the filter
  from `FILTER`, the object from `OBJECT`, the frame type from `IMAGETYP`,
  the camera from `INSTRUME` and the capture time from `DATE-OBS`. A text
  value must be a quoted FITS string of printable ASCII, with the spaces at
  each end removed, and is kept as written (D4). A capture time must be
  `YYYY-MM-DDThh:mm:ss`, with an optional fraction and `Z`, and is read as
  UTC (D6). A value that cannot be used gives its fact no value, and the
  run still succeeds.
- **The asset page shows them.** Text shows as written, in the mono face,
  and wraps when long. A capture time shows as `2026-12-19 21:04:33 UTC`.
  The page refuses an answer whose text or timestamp value does not fit
  its type, or whose type it does not know (D7). Facts keep the server's
  name order (D9).
- Only frames uploaded after this change get the new facts (D8).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `asset-facets`: a facet has one of four value types. Core accepts a text
  value only within its bound and a timestamp only within its range, and
  refuses any other.
- `asset-library`: an entry in an Asset's `facets` array can have the type
  `text` or `timestamp`, and each type's value has a fixed JSON form.
- `fits-frames`: the astro pack declares the five facet schemas, and
  `astro.read-header` reads and proposes the five facts; a frame's upload
  records them.
- `asset-page`: the page shows a text value as written and a timestamp in
  UTC to the second, and refuses a text or timestamp value that does not
  fit its type.

## Impact

- `server/crates/plugin-abi/src/lib.rs`: `FacetType` gains `Text` and
  `Timestamp`; `FacetValue` gains a text variant and a timestamp variant,
  so it is no longer `Copy`; a timestamp type with its range and calendar
  checks; `ABI_VERSION` goes from 5 to 6.
- `server/crates/core/src/operations.rs`: the proposal check, the stored
  type text, the stored JSON and the facet reader learn both types. No
  migration (ADR-017).
- `server/crates/server/src/assets.rs`: no new code is expected, because
  the entry already takes its type and value from `FacetEntry`. Its tests
  change.
- `server/crates/packs/astro/src/`: the five schemas, a FITS string reader
  that keeps a `/` inside quotes, a `DATE-OBS` reader, and the wider
  `astro.read-header`.
- `web/src/AssetPage.tsx`: the facet check and the value format.
- Tests in `server/crates/plugin-abi`, `core`, `packs/astro/tests/`,
  `server/tests/assets.rs` and `web/src/AssetPage.test.tsx`.
- No database migration, new dependency or design token.

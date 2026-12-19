## Why

Nova's frames carry their exposure time, sensor temperature, gain and
offset in the header, but Sidereal shows none of them. Matching
calibration frames later depends on exactly these values. A facet can
hold only a whole number of zero or more today, so `EXPTIME = 0.5` or
`CCD-TEMP = -10.0` has nowhere to go. This story adds the first value
type that can hold them, end to end, so later stories add a type by
following it.

## What Changes

- **A decimal facet value type.** `plugin-abi` adds a decimal type and a
  decimal value, any finite number (D3). This changes the public plugin
  contract, so its version goes up. Core checks a decimal proposal,
  stores it in the existing JSONB value column with no migration, and
  reads it back.
- **The asset read says each facet's type.** Each entry in the `facets`
  array of `GET /api/assets/{id}` gains its value type, `count` or
  `decimal` (D4). Clients that read only `name`, `label`, `value` and
  `unit` are not affected.
- **Four astro facets.** The astro pack declares its first facet schemas:
  `astro.fits.exposure-time` (`seconds`), `astro.fits.sensor-temperature`
  (`°C`), `astro.fits.gain` and `astro.fits.offset` (no unit). Each is a
  decimal that describes the Asset version, at schema version 1 (D5).
- **The header Operator reads them.** `astro.read-header` also proposes
  exposure time from `EXPTIME`, else `EXPOSURE`; sensor temperature from
  `CCD-TEMP`; gain from `GAIN`; and offset from `OFFSET` (D1). It
  proposes nothing for a fact whose keyword is missing or whose value it
  cannot use, and the run still succeeds with the width and height (D2).
- **The asset page shows decimals.** A decimal shows with up to 6
  significant digits, trailing zeros dropped and thousands grouped, such
  as `-9.9 °C` (D4). Counts show as before. Facts keep the server's name
  order (D6).
- Only frames uploaded after this change get the new facts (D7).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `asset-facets`: core accepts a second value type, a decimal, and
  refuses a value that does not fit its facet's type.
- `asset-library`: each entry in an Asset's `facets` array also holds its
  value type.
- `fits-frames`: the astro pack declares the four facet schemas, and
  `astro.read-header` reads and proposes the four facts; a frame's upload
  records them.
- `asset-page`: a decimal fact shows with up to 6 significant digits, and
  a facet whose type the page does not know makes the answer invalid.

## Impact

- `server/crates/plugin-abi/src/lib.rs`: `FacetType` and `FacetValue`
  each gain a decimal variant; `ABI_VERSION` goes from 4 to 5. A decimal
  value is not `Eq`, so `FacetValue` and the types that hold it keep only
  `PartialEq`.
- `server/crates/core/src/operations.rs`: the proposal check, the stored
  type text and the facet reader learn the decimal type. No migration
  (ADR-017).
- `server/crates/server/src/assets.rs`: the asset read adds each facet's
  type.
- `server/crates/packs/astro/src/`: the four schemas, a decimal value
  reader for header cards, and the wider `astro.read-header`.
- `web/src/AssetPage.tsx`: the facet check and the value format.
- Tests in `server/crates/plugin-abi`, `core`, `packs/astro/tests/`,
  `server/tests/assets.rs`, `web/src/AssetPage.test.tsx`, and the facet
  fixtures in `web/src/Access.test.tsx` and `web/src/SignedIn.test.tsx`.
- No database migration, new dependency or design token.

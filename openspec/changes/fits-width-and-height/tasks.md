<!-- Plain language: Each task must make sense to an agent and reviewer without the planning conversation. Name an observable outcome, its location when needed, and how to verify it. Preserve checkbox syntax and tags. -->

## 1. The astro header Operator's contract

- [x] 1.1 [easy] The astro pack registers `astro.read-header`, after `astro.measure-file-size`, accepting exactly `image/fits` and writing exactly `image.width` and `image.height`, and still declares no facet schema; export `READ_HEADER`, `WIDTH_FACET` and `HEIGHT_FACET` from `server/crates/packs/astro/src/lib.rs`, add the empty crate-private `header` module with `read_values`, `whole_number` and `HeaderError` signatures (design Decisions 1 and 4), and start `server/crates/packs/astro/tests/header.rs` with the registration tests, as `tests/file_size.rs` has them: `registry.operator(READ_HEADER)` gives the `accepts()`, `writes()` and pack version above, `registry.facet_schema` finds no width or height schema from the astro pack, and `Registry::execute_operator` answers `NotAccepted` for `image/png`, `image/jpeg` and `image/tiff`; with no `sidereal-core` dependency (fits-frames "The astro pack registers a header Operator for frames") (verify: `cd server && cargo test -p sidereal-pack-astro --test header`) (✓ `cd server && cargo test -p sidereal-pack-astro --test header` passed)

## 2. Reading the header [depends-on: 1]

- [x] 2.1 [medium] `astro.read-header` reads the primary header block by block to the `END` card and proposes `image.width` from `NAXIS1` and `image.height` from `NAXIS2` in one run, ignoring `NAXIS3`: the sample frame gives 8 and 8, a 6000 by 4000 header gives 6000 and 4000, a three-axis cube gives its first two lengths, a free-format `NAXIS1  = 6000 / length of data axis 1` gives 6000, cards between the axis cards are skipped, a 40-card header whose `END` is in its second block gives its values while every read at or after byte 5,760 fails, and a test `Candidate` that returns one byte per read gives 8 and 8 for the sample frame; the run's producer is `astro.read-header` at the astro pack's version and its grants are the two facets. Add a test helper that builds a header from `(keyword, value)` pairs, appends `END`, pads to 2,880 bytes and adds a data block (design Decisions 2, 3 and 6; fits-frames "The astro pack records a frame's pixel dimensions") (verify: `cd server && cargo test -p sidereal-pack-astro --test header`) (✓ `cd server && cargo test -p sidereal-pack-astro --test header` passed)
- [x] 2.2 [medium] A header the Operator cannot read fails the run with `the FITS header could not be read` and proposes nothing: `NAXIS` 1, `NAXIS` 0, no `NAXIS2` card, `NAXIS1` 0, 2,880 bytes with no `END` card, and a 30-byte file holding only the first card (design Decision 4; fits-frames "A FITS header that cannot be read fails the header run") (verify: `cd server && cargo test -p sidereal-pack-astro --test header`) (✓ `cd server && cargo test -p sidereal-pack-astro --test header` passed)
- [x] 2.3 [easy] An axis value counts only as one run of digits after `= ` in bytes 9 and 10, cut at the first `/`, with only spaces around it and at most one leading `+`, fitting in `i64`; `8.0`, `'8'`, `-8`, `8 8`, `9007199254740992` and `99999999999999999999` fail the run with `the FITS header could not be read`, `+6000` gives 6000, and the first of two `NAXIS1` cards counts (design Decision 3; fits-frames "A FITS axis value is a whole number") (verify: `cd server && cargo test -p sidereal-pack-astro --test header`) (✓ `cd server && cargo test -p sidereal-pack-astro --test header` passed)
- [x] 2.4 [easy] The Operator reads no byte after the 2,880-byte block that holds `END`, so the sample frame succeeds with 8 and 8 when every read at or after byte 2,880 fails, and a failed first read, or a failed read at or after byte 2,880 in a 40-card header, fails the run with `the stored file could not be read` and proposes nothing; add a test `Candidate` that fails reads from a given offset (design Decisions 2 and 6; fits-frames "The FITS header Operator reads no pixel data", "A failed read of a frame's stored file fails the header run") (verify: `cd server && cargo test -p sidereal-pack-astro --test header`) (✓ `cd server && cargo test -p sidereal-pack-astro --test header` passed)

## 3. The processing goal [depends-on: 2]

- [x] 3.1 [easy] The `processed` goal in `server/crates/server/src/assets.rs` names `image.measure-file-size`, `astro.measure-file-size`, `image.read-header`, `astro.read-header` and `image.make-preview`, in that order; update the unit test `the_processed_goal_runs_the_file_size_header_and_preview_operators` and add `both_packs_name_the_same_dimension_facets`, which checks the astro pack's `WIDTH_FACET` and `HEIGHT_FACET` against the image pack's (design Decision 5; processing-goals "The processed goal names its Operators in order") (verify: `cd server && cargo test -p sidereal-server --lib`) (✓ `cd server && cargo test -p sidereal-server --lib` passed)
- [ ] 3.2 [medium] An uploaded sample frame ends `satisfied` with the facets `image.file-size` 5760, `image.height` 8 and `image.width` 8, in that order, and with one succeeded run each of `astro.measure-file-size` and `astro.read-header`, in that order, started by the uploader, and no image-pack run; its stored `image.width` and `image.height` name `astro.read-header` at the astro pack's version as their producer; a frame built in the test with `NAXIS` 1 answers 201 and ends `needs_attention` with the one message `the FITS header could not be read`, its file size and no width or height; a PNG's runs stay `image.measure-file-size`, `image.read-header` and `image.make-preview`, and its `image.width` names `image.read-header`. Update `a_frames_upload_records_its_file_size_through_the_astro_pack` and `a_pngs_upload_runs_no_astro_operator` in `server/crates/server/tests/assets.rs` (fits-frames "Upload records a frame's file size", "Upload records a frame's width and height"; processing-goals "A worker carries out each goal apart from the upload") (verify: `cd server && cargo test -p sidereal-server --test assets`)

## 4. The asset page

- [ ] 4.1 [parallel] [easy] The asset page test for a frame with no preview gives `m42.fits` the facets `File size` 5,760 bytes, `Height` 8 pixels and `Width` 8 pixels, and expects the lines `FITS`, `5,760 bytes`, `8 pixels`, `8 pixels` and `Done`, in that order; no code in `web/src/AssetPage.tsx` changes (asset-page "A frame with no preview says so on the page") (verify: `cd web && pnpm test -- AssetPage`)

## 5. Integration [depends-on: 3, 4]

- [ ] 5.1 [easy] The whole gate passes, and every requirement in the change's three spec files (`fits-frames`, `processing-goals`, `asset-page`) has at least one black-box or invariant test; list any requirement without one in the Deviations Ledger and add its test (verify: `mise run check`)

## Deviations Ledger

<!-- Dated notes on small departures from the plan, written during apply. Stop and ask the user about a large one. -->

- 2026-12-19, task 2.1: the failing test `Candidate` (`FailFrom`) that
  task 2.4 names was added in 2.1, because 2.1's two-block scenario needs
  it. Task 2.4 reuses it.
- 2026-12-19, task 2.1: the reader lets the first card with a wanted
  keyword settle it even when that card has no `= ` in bytes 9 and 10; the
  keyword then has no value, so the run fails as unreadable. This keeps
  both spec rules ("only from a card whose bytes 9 and 10 are `= `" and
  "the first card counts") without picking a later card silently.

<!-- Plain language: Each task must make sense to an agent and reviewer without the planning conversation. Name an observable outcome, its location when needed, and how to verify it. Preserve checkbox syntax and tags. -->

Read `design.md` before starting; its decision numbers are cited below.
Server integration tests need the database fixture: run `mise run db-up`
once first.

## 1. The Source contract in plugin-abi

- [ ] 1.1 [medium] A Source names the formats it recognises: `Source::formats()` in `server/crates/plugin-abi/src/lib.rs` defaults to none, `register_pack` refuses a pack whose Source names an empty format or one with a control character with `RegistryError::InvalidSource` naming the Source, `ABI_VERSION` becomes 4, and the image pack's manual-upload Source names `PNG`, `JPEG` and `TIFF` from its formats table (design Decision 2; image-upload "A Source names the formats it recognises") (verify: `cd server && cargo test -p sidereal-plugin-abi && cargo test -p sidereal-pack-image --test recognition`)
- [ ] 1.2 [complex] `Registry::execute_sources` offers a candidate to each Source in registration order: a refusal or "cannot run yet" passes it on, the first proposal wins and no later Source runs, a failure or cancellation stops at once, and when all refuse it returns `ExecutionError::Refused` with `only <formats> files are supported`, each name once, joined with `, ` and a last ` and `, or `no file format is supported` (design Decisions 1 and 2; image-upload "The refusal lists each format once, in order") (verify: `cd server && cargo test -p sidereal-plugin-abi`)

## 2. The astro pack [depends-on: 1]

- [ ] 2.1 [medium] The sample frame `server/crates/packs/astro/tests/fixtures/mono-16-8x8.fits` (5,760 bytes) exists with a `README.md` giving its recipe; a test rebuilds the bytes from the recipe and matches the file, and a test checks the README names every file in the folder (design Decision 9; fits-frames "Each sample frame is described beside it") (verify: `cd server && cargo test -p sidereal-pack-astro`)
- [ ] 2.2 [medium] The `astro.fits` Source accepts a candidate whose first header card is `SIMPLE  = ` with value `T`, proposes kind `image` and media type `image/fits`, names the format `FITS`, reads only the first 30 bytes, and refuses anything else with `only FITS files are supported`; replace the stub test in `tests/registration.rs` (design Decision 4; fits-frames recognition, first-card and format-name requirements) (verify: `cd server && cargo test -p sidereal-pack-astro`)
- [ ] 2.3 [easy] The astro pack declares the facet `astro.file-size` (label `File size`, unit `bytes`, version 1, Asset version scope) and registers `astro.measure-file-size`, which accepts exactly `image/fits` and proposes the version's byte count (design Decision 5; fits-frames "The astro pack records a frame's file size") (verify: `cd server && cargo test -p sidereal-pack-astro`)

## 3. Upload and the library API [depends-on: 2]

- [ ] 3.1 [medium] Upload runs every registered Source in turn: `core::ingest` drops `IngestRequest.source` and calls `execute_sources`, the upload route names no Source, and server tests with test Registries show a refusal passing the file on, the first accepting Source deciding, a failing Source giving 503, a "cannot run yet" Source passed over, and the 415 body built from the test Sources' format names (design Decision 1; image-upload "Manual upload executes a registered Source", "Upload offers the file to each Source in turn", "A refused upload names every format the Sources recognise") (verify: `cd server && cargo test -p sidereal-core ingest && cargo test -p sidereal-server --test assets source`)
- [ ] 3.2 [medium] The production Registry registers the image pack before the astro pack, so `nebula.png` is provenanced to `image.manual-upload`, the sample frame to `astro.fits`, and GIF, SVG, empty bytes and text named `nebula.tif` or `m42.fits` get 415 with `only PNG, JPEG, TIFF and FITS files are supported`; update the existing 415 tests that expect the image pack's own reason (design Decision 3; image-upload "Image recognition uses the bytes") (verify: `cd server && cargo test -p sidereal-server --test assets unsupported`)
- [ ] 3.3 [medium] The `processed` goal runs `image.measure-file-size`, `astro.measure-file-size`, `image.read-header` and `image.make-preview`, in that order, so an uploaded frame ends `satisfied` with only the facet `astro.file-size` 5760, no image-pack run and `preview_url` `null`, while a PNG gets no astro run (design Decision 5; fits-frames "Upload records a frame's file size") (verify: `cd server && cargo test -p sidereal-server --test assets frame`)
- [ ] 3.4 [easy] Every list entry, 201 and 409 upload answer and Asset message holds `media_type` from `assets::entry()`, and still holds no `facets` or `processing_messages`; update the tests that asserted it was absent (design Decision 6; asset-library list, read, message and media-type requirements) (verify: `cd server && cargo test -p sidereal-server --test assets media_type && cargo test -p sidereal-server --test events`)

## 4. The web interface

- [ ] 4.1 [medium] The Library shows `No preview yet.` in the frame of an `image/fits` entry whose `preview_url` is `null`, requests no original for it, and shows its preview once one arrives; a TIFF with no preview still loads its original; a list entry or Asset message with no valid `media_type` is not valid. Add `mediaType` and `noPreviewYet()` to `web/src/entry.ts`, and add the placeholder to the Library section of `DESIGN.md` first (design Decisions 7 and 8; image-upload "The Library shows each image through its preview", "The Library needs each entry's media type") (verify: `cd web && pnpm test -- Library upload && pnpm design:lint`)
- [ ] 4.2 [medium] The asset page names `image/fits` as `FITS`, and for an `image/fits` Asset with no preview shows `No preview yet.` in the image's frame with its name, facts and processing state, requests no original and shows no `Expand` control; add both to the Asset page section of `DESIGN.md` first (design Decisions 7 and 8; asset-page "The asset page shows the image's format", "A frame with no preview says so on the page") (verify: `cd web && pnpm test -- AssetPage && pnpm design:lint`)

## 5. Integration [depends-on: 3, 4]

- [ ] 5.1 [easy] The whole gate passes, and every requirement in the change's four spec files (`fits-frames`, `image-upload`, `asset-library`, `asset-page`) has at least one black-box or invariant test; list any requirement without one in the Deviations Ledger and add its test (verify: `mise run check`)

## Deviations Ledger

<!-- Dated notes on small departures from the plan, written during apply. Stop and ask the user about a large one. -->

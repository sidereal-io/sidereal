## Why

Nova uploads a FITS frame, but the Library and the asset page show `No
preview yet.` in place of the picture. The preview helper that bounds
decoding to 512 MiB (ADR-020) is open to the image pack only, and the
astro pack cannot use it, because a pack must not depend on another pack.
This story opens the helper to a second pack and gives a 16-bit mono frame
its first preview. It is half of the exit demonstration of #357.

## What Changes

- The astro pack registers a preview Operator, `astro.make-preview`. It
  accepts exactly `image/fits` and makes one JPEG preview of a frame as a
  derived Asset. The Library, the asset page and the image viewer show it
  as they show any other preview. The web needs no change.
- The preview decodes the first image of a frame with `BITPIX` 16 and
  `NAXIS` 2, uncompressed (D2). It applies `BZERO` and `BSCALE`, then
  scales each value to 8 bits as a 16-bit TIFF is scaled today, with no
  brightening. A `BLANK` pixel and a negative value show black (D3).
  With a `ROWORDER` card of `BOTTOM-UP`, the first stored row shows at
  the bottom; otherwise it shows at the top (D6).
- Any other frame fails its preview run with
  `the FITS image type is not supported` (D2). A damaged or short frame
  fails with `the FITS image could not be decoded`, and a failed read
  with `the stored file could not be read` (D4). The memory, side-length
  and time-out limits and reasons of the image previews apply unchanged.
- The `processed` goal runs `astro.make-preview` after
  `image.make-preview`.
- The preview contract moves into `plugin-abi` (D1, provisional): the
  preview runner, the list of preview failures with their exit statuses,
  and a new trait through which a pack decodes an image and returns 8-bit
  gray or RGB rows. The helper in the server picks the pack's decoder by
  media type and holds the one JPEG writer for every pack. The image pack
  keeps its decoders and its scaling and loses its JPEG writer. This is a
  public contract change, so `ABI_VERSION` goes from 6 to 7. The contract
  stays open to change until M2. A new ADR records the choice with status
  Proposed, so that the pull request can debate it before it is accepted.
  The build starts only after a person accepts it (D7).
- The astro pack's fixtures gain the frames that the tests need, each
  with a recipe in the fixtures README (D5).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `fits-frames`: the astro pack registers a preview Operator and makes a
  preview of a 16-bit mono frame, with its scaling, its supported frames
  and its failure reasons. The fixtures requirement lists the new sample
  frames.
- `processing-goals`: the `processed` goal names `astro.make-preview` as
  its last Operator.
- `asset-library`: a frame's list entry carries its preview's URL, not
  `null`.

## Impact

- **Code:** `server/crates/plugin-abi` (new preview contract);
  `server/crates/packs/image` (`preview.rs` and each format's decoder now
  implement the shared contract; the JPEG writer leaves);
  `server/crates/packs/astro` (a FITS pixel decoder, the preview Operator,
  a header reader that can also run in the helper, new fixtures);
  `server/crates/server` (`preview.rs`, `preview_worker.rs` and
  `assets.rs`: decoder dispatch by media type, the JPEG writer, the
  goal's Operator list).
- **Public contract:** `plugin-abi` gains public preview types. The code
  that uses `sidereal_pack_image::preview` today, which is the server, its
  tests and the image pack's own test runner
  (`packs/image/tests/common/runner.rs`), moves to the `plugin-abi`
  names.
- **Dependencies:** `jpeg-encoder` becomes a normal dependency of the
  server, which has it as a dev-dependency today. The image pack keeps it
  as a dev-dependency only, for the test input its JPEG tests build. No
  new crate. No C library: the FITS decoder is plain Rust
  inside the helper's bounded heap.
- **Data:** no schema change and no migration. A frame uploaded before
  this change keeps a satisfied goal with no preview, as for any goal
  that gains an Operator later.
- **Docs:** a new ADR in `docs/decisions/` with status Proposed.

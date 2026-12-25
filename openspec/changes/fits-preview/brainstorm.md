<!-- Write questions and answers so a reader without the conversation can understand each decision and its source. Keep the confirmation marker exactly as written. -->

## Story

#604 fits-preview — a 16-bit mono FITS frame shows a preview in the library and viewer,
https://github.com/sidereal-io/sidereal/issues/604

## Decisions

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | How does `packs/astro` use the preview helper, when `check-arch.sh` forbids it to depend on `packs/image`? | Option B, provisional: `plugin-abi` gets the preview runner, the failure list and a trait through which a pack returns 8-bit grey or RGB rows; the helper in the server holds the one JPEG writer for every pack. The ADR has status Proposed and lists option A (one whole preview job per pack, contract in `plugin-abi`) and option C (no `plugin-abi` change, a second runner trait in `packs/astro`) as alternatives. The pull request is where the choice is debated before acceptance. | User |
| D2 | Which FITS frames does this story preview? | Only a first image with `BITPIX` = 16 and `NAXIS` = 2, uncompressed. Every other frame (another `BITPIX`, or `NAXIS` other than 2, `NAXIS3` = 1 or 3 included) fails its preview run with `the FITS image type is not supported`. #606, #607 and #609 widen the set or reword the reason. | Assumption |
| D3 | How does a 16-bit FITS sample become an 8-bit preview value? | Physical value v = `BZERO` + `BSCALE` × stored value, with `BZERO` 0 and `BSCALE` 1 when the cards are missing. Clip v to 0 to 65,535, then show round(v × 255 / 65,535), as a 16-bit TIFF is scaled today. Negative values and pixels equal to `BLANK` show black. | Assumption |
| D4 | What reason does a failed FITS preview run record? | `the FITS image could not be decoded` when the header cannot be read or the data stops before `NAXIS1` × `NAXIS2` samples; `the stored file could not be read` when a read of the stored file fails. The memory, side-length and decoder-stopped reasons stay as they are. | Assumption |
| D5 | Does the story need a new sample frame, or does the existing fixture serve? | `server/crates/packs/astro/tests/fixtures/mono-16-8x8.fits` (8 × 8, `BITPIX` 16, no `BZERO`) already exists with a recipe test. The story reuses it, and adds fixtures only where a test needs a case it lacks, such as `BZERO` = 32768 or a short data block, each with a recipe in the fixtures README. | Evidence: server/crates/packs/astro/tests/fixtures/README.md |
| D6 | Which way up does a frame's preview show? The FITS standard puts the first stored row at the bottom, but many capture programs write the top row first and say so in a `ROWORDER` card, which the standard does not define. | Read `ROWORDER`. With `BOTTOM-UP`, the first stored row shows at the bottom. With `TOP-DOWN`, any other value or no card, it shows at the top. Asked during the plan step, after the ledger was confirmed. The user chose this answer after plan review round 1. | User |
| D7 | Does the build start before ADR-026 is accepted? | No. ADR-026 keeps the status Proposed, and the run stops after the plan for the debate in the pull request. The build starts only after a person accepts ADR-026. If the debate picks option A or C, the plan is revised first. | User |
| D8 | Which plan revisions follow plan review round 1? | All of (a) to (f): spec deltas for the `bad.fits` messages and the `m42.fits` list entry; the image pack's unit tests adapt to the decoder traits and keep `jpeg-encoder` as a dev-dependency; `ABI_VERSION` goes to 7, `Candidate` replaces `PreviewInput`, and the JPEG writer checks the decoder's sides; the no-read rules move from the Operator to the FITS decoder; wider verify commands for tasks 2.5 and 3.3; the four Suggestion edits. | Assumption |

## Changes from the story

None. The story stands as written: brightening (#605), other bit depths (#606), colour (#609) and frames over the memory limit (#610) stay out.

Confirmed by user: yes

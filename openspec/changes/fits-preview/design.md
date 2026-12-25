## Context

Today one pack owns the whole preview job:

- `packs/image/src/preview.rs` holds `PreviewRunner`, `JobFailure` (each
  failure's helper exit status and reason), `Pixels`, the 16-bit to 8-bit
  scaling (`to_8_bits`), the side and budget checks, and the JPEG writer
  (`encode`, through the `jpeg-encoder` crate).
- `packs/image/src/formats/` decodes PNG, JPEG and TIFF into `Pixels`
  through the internal `ImageFormat::render_preview`.
- The helper binary, `sidereal-preview-worker`, runs
  `server/src/preview_worker.rs`. On its bounded decoder thread it calls
  `sidereal_pack_image::preview::make_preview` directly.
- `server/src/preview.rs` holds `WorkerRunner`, which implements the image
  pack's `PreviewRunner`. It runs one helper at a time, and it maps the
  helper's exit status to a reason with `JobFailure::reason`, which reads
  the format name from the image pack's format table.
- `packs/astro/src/header.rs` reads a primary header to `END`, but only
  through an `AssetContext`. Its `whole_number` refuses a sign, so it
  cannot read `BITPIX` -32 or `BLANK` -1.

Constraints: a pack depends on `plugin-abi` only (`check-arch.sh`); every
allocation of a decode happens on the helper's bounded heap (ADR-020), so
no C library; `plugin-abi` is public but unfrozen until M2.

## Goals / Non-Goals

**Goals:**

- A preview contract in `plugin-abi` that both packs implement, with one
  JPEG writer in the server (D1, option B).
- A FITS decoder in `packs/astro` that runs inside the helper, on the
  helper's heap, for a 16-bit mono first image (D2, D3, D6).
- Image previews keep every reason, limit and pixel value they have
  today.

**Non-Goals:**

- Loading a third-party pack's decoder into the helper. The helper links
  the compiled-in packs only.
- A shared, generic preview Operator in `plugin-abi`. Each pack keeps its
  own small Operator.
- Brightening (#605), other bit depths (#606), colour (#609), and
  frames over the memory limit (#610).

## Test Seams

- **Primary test seam:** `server/crates/server/tests/preview_worker.rs`,
  section "the preview job, through the image pack's Operator". Its
  `preview()` helper runs an Operator through `Registry::execute_operator`
  with a real `WorkerRunner` and the real helper binary, and its
  `decode()` reads the JPEG back. It gains an astro registry, so every
  FITS preview scenario runs end to end through the helper. The image
  scenarios in the same file prove that the refactor changed nothing.
- **Existing seams reused:**
  - `server/crates/server/tests/assets.rs` (upload, goal, library list,
    preview download) for "Upload makes a frame's preview" and the
    processing-goals scenarios.
  - `server/crates/packs/astro/tests/fixtures.rs` (each fixture rebuilt
    from its README recipe) for `mono-16-bzero-8x8.fits`.
  - The unit tests in `server/crates/server/src/assets.rs` that check the
    goal's Operator list and the names the two packs share.

## Scrutiny Tier & Blast Radius

- **Tier:** high. The change adds a public `plugin-abi` contract and
  touches four crates and the helper's trust boundary.
- **Blast radius:** `plugin-abi` (new `preview` module); `packs/image`
  (preview path refactored, JPEG writer removed); `packs/astro` (header
  reader generalised, new decoder and Operator, constructor change);
  `server` (helper dispatch, JPEG writer, runner reasons, registry, goal
  plan). No database schema, API shape or web change.

## Decisions

### 1. The preview contract moves into `plugin-abi` (ADR, Proposed)

A new module, `plugin-abi/src/preview.rs`, re-exported from the crate
root, holds:

| Item | What it is |
|---|---|
| `PreviewRunner` | Moved unchanged from the image pack. |
| `PreviewFailure` | `JobFailure`, renamed for a public name. Same six variants and exit statuses 70 to 75. `reason(self, format: &str)` takes the format name, such as `FITS`, instead of a media type. |
| `MAX_PREVIEW_SIDE`, `check_preview_sides` | The 65,500-pixel side limit and its check, moved from the image pack. |
| `PreviewColor` | `Gray` or `Rgb`. |
| `PreviewImage` | A decoded image: `width`, `height`, `color`, and `row(y, out)`, which fills one top-to-bottom row of 8-bit samples (1 or 3 per pixel). |
| `PreviewDecoder` | `media_type`, `format_name`, and `decode(input: &mut dyn Candidate, budget)`, which returns a `PreviewImage` or a `PreviewFailure`. |

A decoder reads its input through the existing `Candidate` trait, which
already gives `size` and a positioned `read_at`. A second trait with the
same two methods would add nothing. A decoder owns its own checks, in the
order the specs give: type, then sides, then budget, then pixels.

The contract changes, so `ABI_VERSION` goes from 6 to 7, with a line in
its version list. Alternatives (options A and C) are in the
ADR. This is the decision the pull request debates; the rest of the
design follows it.

### 2. Each pack exports its decoders; the server links them

Each pack exposes `pub fn preview_decoders() -> &'static [&'static dyn
PreviewDecoder]`. The server's `preview` module joins the two lists into
one table. The helper finds a decoder by its media-type argument; with no
match it fails with `PreviewFailure::Invalid`, as today. `WorkerRunner`
finds the format name for a reason in the same table, and uses `image`
when it finds none.

The Operator copies the whole stored file to the helper, as it does
today. The rules that limit reads, "no byte after the last sample" and
"no pixel data over the memory limit", apply to the decoder in the
helper, so its tests assert them through the `PreviewDecoder` trait with
a counting `Candidate`.

A server unit test checks that no media type appears twice in the table
and that each pack's preview Operator accepts exactly the media types of
that pack's decoders, as the facet-name test does today.

Alternative: a `Pack::preview_decoders` method on the registry. Rejected
for now: the helper would have to build packs, and `ImagePack::new` needs
a runner the helper does not have.

### 3. The one JPEG writer lives in the server

`encode` and its `Rows` adapter move from the image pack to a new server
module, `server/src/preview_jpeg.rs`, and take a `&dyn PreviewImage`.
Before it writes, it runs `check_preview_sides` on the image's width and
height and fails with `TooLarge` on a breach, so a decoder that skips the
check cannot reach the encoder with a side over 65,500. `fill_buffers`
asks the image for one row into a scratch buffer and passes it to the
encoder. Quality 90, baseline, 4:4:4, luma for gray. `jpeg-encoder`
becomes a normal dependency of the server (it is a dev-dependency there
today).

### 4. The image pack adapts its formats; its pixels stay

`Pixels` implements `PreviewImage`: `row` runs the existing `to_8_bits`
over one row, so alpha over black and every scaling rule stay in the
pack. Each `ImageFormat` gets a small `PreviewDecoder` wrapper that calls
`render_preview` through an adapter from `Candidate` to the internal
`ImageInput`. `make_preview`, `render`, `encode`, `JobFailure` and
`MAX_SIDE` leave the pack; `MakePreview` keeps its id and behaviour and
takes the runner from `plugin-abi`.

The pack's unit tests that call `preview::render` today
(`formats/tiff.rs` and `measured_preview` in `src/testing.rs`) call
`PreviewDecoder::decode` and read rows with `PreviewImage::row` instead.
Their inputs and expected values stay. `formats/jpeg.rs` builds its test
input with `jpeg-encoder`, so the image pack keeps that crate as a
dev-dependency. `tests/preview_worker.rs` in the server imports
`PreviewRunner` from `plugin-abi`. "Unchanged" in the tasks means the
image scenarios and their assertions, not the test code's calls.

### 5. The astro header reader reads any positioned input

`header::read_values` takes an internal `Input` trait with an
implementation for `AssetContext` (the header Operator, with the
cancellation check it has today) and one for `dyn Candidate` (the
helper). It returns the values and the offset of the first data block:
the block after the one that holds `END`. A new `integer` reader returns
an `i64` and accepts
one leading `+` or `-`, for `BITPIX`, `NAXIS` and `BLANK`.

### 6. The FITS decoder keeps 8-bit shown values

`packs/astro/src/preview.rs` holds `FitsDecoder` (media type
`image/fits`, format name `FITS`) and the `astro.make-preview` Operator.
`decode`:

1. Reads `BITPIX`, `NAXIS`, `NAXIS1`, `NAXIS2`, `BZERO`, `BSCALE`, `BLANK`
   and `ROWORDER`. A missing `END` or a read failure ends here.
2. `BITPIX` or `NAXIS` missing or not whole: `Invalid`. Whole but not 16
   and 2: `Unsupported`.
3. An axis length that is not whole or is less than 1, or a `BZERO`,
   `BSCALE` or `BLANK` value of the wrong kind: `Invalid`. An axis length
   that is whole and above 65,500 is not `Invalid`; step 4 gives
   `TooLarge`. This includes a length above `u32::MAX`: the decoder
   compares each length with 65,500 as an `i64` before it narrows it to
   `u32` for `check_preview_sides`, so a failed narrowing never becomes
   `Invalid`.
4. `check_preview_sides`, then `NAXIS1 × NAXIS2 ≤ budget` (checked
   multiply): `TooLarge` or `Budget`. No pixel data has been read yet.
   Then, when `data offset + 2 × NAXIS1 × NAXIS2` is more than the
   input's `size`, the frame is short: `Invalid`, with no pixel buffer
   reserved and no pixel data read.
5. Reserves the pixel buffer once, with `Vec::with_capacity(NAXIS1 ×
   NAXIS2)`, so that it never grows. The helper's `realloc` holds the old
   and the new block together, which a growing buffer would count twice
   against the budget. Builds a 65,536-entry lookup table from stored
   sample to shown value (step 1 of the spec's rule for `BLANK`, then
   `BZERO`, `BSCALE`, clip, scale, round), then reads the data in 64 KiB
   chunks and stores one byte per pixel. The last chunk ends at the last
   sample, `data offset + 2 × NAXIS1 × NAXIS2`, so the decoder reads no
   byte after it. `Candidate::read_at` can return fewer bytes than asked
   for, so the decoder calls it again until the chunk is full. A sample
   can be split across two calls. `Ok(0)` before the last sample is
   `Invalid`; an `Err` is `Unreadable`.
6. `row(y)` returns stored row `y`, or row `height − 1 − y` when
   `ROWORDER` is `BOTTOM-UP`.

One byte per pixel halves the memory of keeping the 16-bit samples, so
the budget check counts `NAXIS1 × NAXIS2` bytes, as the spec says. The
lookup table costs 64 KiB and makes the scaling one index per sample.

### 7. `AstroPack` takes the runner

`AstroPack` becomes `AstroPack::new(runner: Arc<dyn PreviewRunner>)`, as
`ImagePack` is. `production_registry` passes the one `WorkerRunner` to
both packs, so their previews share the one slot and the two-minute
deadline. The astro pack's tests get a `NoPreviews` runner in
`tests/common/`, as the image pack's have. The goal plan adds
`astro.make-preview` after `image.make-preview`.

### 8. One new fixture; other frames are built in tests

`mono-16-bzero-8x8.fits` is the frame capture programs write: `BZERO`
32768, `BSCALE` 1, `ROWORDER` `'TOP-DOWN'`, physical value
`1,040 × (8y + x)`. Its recipe goes in the fixtures README, and
`tests/fixtures.rs` rebuilds it. Every other frame a scenario needs is
built in the test from cards, with a small builder in the test code.

## Risks / Trade-offs

- [The refactor changes an image preview's pixels or reason] → Move the
  code first with no FITS code, and run the existing image tests in
  `preview_worker.rs` and the image pack before the FITS work starts.
- [A reason loses its format name when the lookup leaves the image pack]
  → The existing tests assert `the TIFF image type is not supported` and
  the PNG and JPEG reasons; keep them unchanged.
- [`plugin-abi` gains a contract that the debate may reject] → The ADR is
  Proposed, and the build starts only after a person accepts it (D7). If
  the debate picks option A or C, the plan is revised before the build.
  Those options reuse most of the decoder and fixture work, so a change of
  option moves code but does not redo it.
- [Two packs claim one media type, and the helper picks the wrong
  decoder] → The server unit test in decision 2.
- [The generalised header reader changes the header Operator] → The
  existing `tests/header.rs` in the astro pack runs unchanged.
- [A third-party pack cannot add a decoder to the helper] → Accepted until
  plugins load at run time; the ADR records it.

## Migration & Rollback

N/A for data: no schema change. A frame uploaded before this change keeps
its satisfied goal and has no preview. Rollback is a revert; previews
already made stay valid derived Assets.

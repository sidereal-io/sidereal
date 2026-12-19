## Context

- The astro pack (`server/crates/packs/astro/src/lib.rs`) has a FITS Source,
  `astro.fits`, that reads only the first 30 bytes, and a file-size
  Operator, `astro.measure-file-size`, that writes the image pack's
  `image.file-size`. It depends on `sidereal-plugin-abi` only.
- The image pack owns `image.width` and `image.height` (count, `pixels`,
  Asset version). Its header Operator, `image.read-header`, accepts PNG,
  JPEG and TIFF, and fails with `the <FORMAT> header could not be read` or
  `the stored file could not be read`.
- Core refuses a proposal for a facet that is not in the Operator's
  registered `writes()` list. For a compiled-in pack that list is the grant
  (D4). Core skips an Operator whose `accepts()` list does not hold the
  version's media type, and records no run.
- An Operator reads through `AssetContext::read_candidate(offset, buf)`,
  which returns at most `AssetContext::MAX_READ` (64 KiB) per call and
  never past the candidate's end. `AssetContext::is_cancelled()` tells it
  the host stopped the run.
- The `processed` goal's Operator list is a `Vec<String>` built in
  `server/crates/server/src/assets.rs`. A unit test there checks that the
  astro pack's `FILE_SIZE_FACET` equals the image pack's.
- A FITS header is a run of 2,880-byte blocks of 80-byte header cards,
  ended by an `END` card. The pixel data starts at the next block.

## Goals / Non-Goals

**Goals:**

- One FITS header reader in the astro pack that later header stories
  extend: it walks every card to `END` once and keeps the values it is
  asked for.
- `astro.read-header` proposes `image.width` and `image.height` and fails
  with one generic reason for any header it cannot read.

**Non-Goals:**

- Reading any keyword other than `NAXIS`, `NAXIS1` and `NAXIS2`.
- Specific failure reasons (#607), extensions after the primary header,
  string or floating-point values, `CONTINUE` cards.
- Any change to `plugin-abi`, `core`, the image pack or `web/` code.

## Test Seams

- **Primary test seam:** `Registry::execute_operator` over the astro pack,
  in `server/crates/packs/astro/tests/`. It runs the Operator through the
  public contract with an in-memory `Candidate`, and returns the proposals
  and the failure reason. The existing `tests/file_size.rs` uses it. The
  tests build each header in memory with a `card(keyword, value)` helper
  like the one in `tests/fixtures.rs`, so no new committed fixture is
  needed.
- **Existing seams reused:** the server's upload tests in
  `server/crates/server/tests/assets.rs` (`Instance`, `uploaded_ids`,
  `read_asset`, `runs_over`) for the goal and the stored values; the unit
  tests in `assets.rs` for the goal list and the facet-name check;
  `web/src/AssetPage.test.tsx` for the frame's page.

## Scrutiny Tier & Blast Radius

- **Tier:** low
- **Blast radius:** the astro pack gains one Operator; the server's
  `processed` goal gains one entry. No contract, schema, migration or
  authorization change. A PNG, JPEG or TIFF is untouched: core never runs
  the new Operator over one.

## Decisions

### 1. A header module in the astro pack, separate from the Operator

Add `server/crates/packs/astro/src/header.rs` with a crate-private reader:

```rust
pub(crate) enum HeaderError { Unreadable, Storage }

/// Read the primary header to `END`, and return the first value of each
/// keyword in `wanted`, as the raw bytes between `= ` and any `/`.
pub(crate) fn read_values(
    context: &mut AssetContext<'_>,
    wanted: &[&str],
) -> Result<Vec<Option<Vec<u8>>>, HeaderError>;

/// The value bytes as a whole number, by the spec's rule.
pub(crate) fn whole_number(value: &[u8]) -> Option<i64>;
```

`lib.rs` adds `ReadHeader`, which calls `read_values` for `NAXIS`,
`NAXIS1` and `NAXIS2`, applies D5 and proposes the two facets.

- Why: later stories add keywords by asking for more names, not by
  writing a second reader. Keeping the card walk apart from the Operator
  lets it grow without touching the Operator's rules.
- Rejected: reading the cards by position (card 3 is `NAXIS`, card 4
  `NAXIS1`), as the FITS standard orders them. It is simpler, but it fails
  a file from a writer that puts a card in between, and later keywords
  have no fixed place anyway.

### 2. Read block by block, stop at `END`, never past its block

The reader reads one 2,880-byte block at a time, filling it with repeated
`read_candidate` calls, since a call may return fewer bytes than asked, and
checks `is_cancelled()` before each call. It then walks the block's 36
cards and stops at the `END` card: no card after `END` is read, even in the
same block, and no later block is read. If the candidate ends partway
through a block, the reader walks the whole cards it got and stops there;
the header is `Unreadable` only when none of them is `END`. A read error or
a cancelled run is `Storage`.

- Why: whole blocks match how FITS lays out a header and how the spec
  bounds the read ("no byte after the block that holds `END`"). A block
  is far below `MAX_READ`, so one block is at most one or two calls.
- There is no other cap. The upload limit (100 MiB) bounds the file, and
  the reader keeps only the wanted values, not the cards, so memory stays
  one block.

### 3. Match keywords and values strictly

The reader works on bytes and never decodes a card as text, so a
non-ASCII byte in a comment changes nothing. A card's keyword is bytes 1 to
8, compared with the wanted name padded with spaces to 8 bytes. A card holds a value only when bytes 9 and 10 are
`= `. The value text is bytes 11 to 80, cut at the first `/`. The first
card with a wanted keyword fills its slot, whatever its value bytes hold;
later ones are ignored. The `END` card is
`END` and five spaces in bytes 1 to 8.

`whole_number` trims only the space byte (0x20), not tabs or line breaks,
takes an optional single leading `+`, then requires one or more ASCII
digits and nothing else, and parses them as `i64`. A sign of `-`, a decimal
point, a quote, a non-ASCII byte, or a value above
`sidereal_plugin_abi::MAX_COUNT` (9,007,199,254,740,991, the largest count
a facet holds) gives `None`. Without that bound, core would refuse the
proposal and record its own facet error instead of
`the FITS header could not be read`.

- Why: these are the spec's rules, and they need no FITS library. A
  `/` inside a quoted string would cut the text early, but the reader only
  parses whole numbers, which never hold a quote, so the result is the
  same: not a whole number.
- Rejected: a FITS crate such as `fitsio` (needs CFITSIO, a C library) or
  `fitsrs`. Either is a new dependency for three integers, and the pack
  reads through `AssetContext`, not a file.

### 4. The Operator applies D5 and words both failures as the image pack does

`ReadHeader::run`:

1. `read_values(context, &["NAXIS", "NAXIS1", "NAXIS2"])`. `Storage`
   fails with `the stored file could not be read`; `Unreadable` fails with
   `the FITS header could not be read`.
2. Each value must be present and a whole number. `NAXIS` must be 2 or
   more; `NAXIS1` and `NAXIS2` must be 1 or more. Any miss fails with
   `the FITS header could not be read`.
3. Propose `image.width` = `NAXIS1` and `image.height` = `NAXIS2` as
   `FacetValue::Integer`. A refused proposal fails with
   `the proposal was refused`, as the other Operators do.

Its id is `astro.read-header`, exported as `READ_HEADER`, with
`WIDTH_FACET` and `HEIGHT_FACET` constants holding `image.width` and
`image.height`. `writes()` returns those two; `accepts()` returns
`["image/fits"]`. The pack registers it after `MeasureFileSize`.

- Why: the same two messages the image pack uses keep a goal's messages
  consistent across formats (D6).

### 5. The goal runs `astro.read-header` after `image.read-header`

`assets.rs` imports `sidereal_pack_astro::READ_HEADER as FRAME_READ_HEADER`
and puts it after `READ_HEADER` and before `MAKE_PREVIEW`. The unit test of
the goal's list changes to match. A new unit test,
`both_packs_name_the_same_dimension_facets`, checks the astro pack's
`WIDTH_FACET` and `HEIGHT_FACET` against the image pack's, as the file-size
test does.

- Why: it mirrors the file-size pair, so each pack's Operator for one fact
  sits beside the other's. Core skips whichever one does not accept the
  version, so the order changes no result.

### 6. Tests build headers in memory

`tests/header.rs` holds the Operator's tests. A helper builds a header from
`(keyword, value)` pairs, adds `END`, pads to 2,880 bytes, and adds a data
block. A `Candidate` wrapper fails any read at or after a given offset, for
the read-bound and storage scenarios. The server test uploads the committed
sample frame for the 8 by 8 case and a frame built in the test for the
`NAXIS` 1 case.

No ADR: Decisions 1 to 6 are local to the astro pack and easy to reverse.
D4 settled who writes the facets without a contract change.

## Risks / Trade-offs

- [A header with thousands of blocks and no `END` makes the Operator read
  the whole file] → It reads at most the 100 MiB upload limit, in 2,880-byte
  steps, and checks cancellation before each read. That is the same order
  of cost as the BLAKE3 check core makes over the whole stored file after
  every run. Before the upload limit is raised, add a header-size cap, as
  the image pack has for a JPEG header.
- [The astro pack's facet names drift from the image pack's] → The
  server's unit test compares them, as it does for `image.file-size`.
- [A frame whose writer repeats `NAXIS1` gets the first value] → The spec
  states it, and a later story can change it with #607's reasons.
- [The sample frame is square, so a swapped width and height would pass
  with it] → The 6000 by 4000 scenario catches a swap.

## Migration & Rollback

N/A. No schema or data changes. Frames uploaded before this change keep no
width or height; their goals are `satisfied` and are not run again.
Rolling back removes the Operator from the goal; stored values stay and
show as before.

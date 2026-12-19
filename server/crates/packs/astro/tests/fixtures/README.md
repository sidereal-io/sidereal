# Astro test fixtures

These are the sample frames that the astro pack's tests and the server's
upload tests read. Each one is synthetic: it holds no sky, so anyone can
make it again from the recipe below. A test in `tests/fixtures.rs` builds
each file from its recipe and checks that it matches the committed bytes,
so this page cannot drift from the files.

| File | What it is |
|---|---|
| `mono-16-8x8.fits` | A single-image FITS file of 8 by 8 pixels with 16-bit signed integer samples, 5,760 bytes long. |

## How `mono-16-8x8.fits` is made

The file is two blocks of 2,880 bytes each.

1. **The header block.** Six cards of 80 bytes each, in this order:

   | Keyword | Value |
   |---|---|
   | `SIMPLE` | `T` |
   | `BITPIX` | `16` |
   | `NAXIS` | `2` |
   | `NAXIS1` | `8` |
   | `NAXIS2` | `8` |
   | `END` | (none) |

   Each card but `END` uses the standard fixed format: the keyword
   left-aligned in bytes 1 to 8, `= ` in bytes 9 and 10, and the value
   right-aligned to end at byte 30. The rest of the card is spaces. So the
   first card starts `SIMPLE  = ` and has `T` at byte 30. The `END` card is
   `END` followed by 77 spaces. Spaces fill the block after the `END` card.

2. **The data block.** 64 samples, row by row from row 0, each a
   big-endian signed 16-bit integer. The sample at column `x` and row `y`,
   both counted from 0, is `256 × (8y + x)`, so the samples run from 0 to
   16,128. Zero bytes fill the block after the last sample.

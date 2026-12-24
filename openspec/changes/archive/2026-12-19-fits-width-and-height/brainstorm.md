<!-- Plain language: Write questions and answers so a reader without the conversation can understand each decision and its source. Keep the confirmation marker exactly as written. -->

## Story

#601 fits-width-and-height — a FITS frame shows its pixel width and height
https://github.com/sidereal-io/sidereal/issues/601

## Decisions

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | What is in and out of scope? | In: a `packs/astro` Operator that accepts `image/fits`, reads the primary header and proposes width and height from `NAXIS1` and `NAXIS2`. Out: any other header value, and specific reasons for a malformed header (#607). | Evidence: #601 packet, Scope |
| D2 | Which processing goal runs the new Operator? | The goal every new original gets (`processed` in `server/crates/server/src/assets.rs`), so it runs on every FITS upload. | Evidence: #601 packet, Scope |
| D3 | How do the values show on the asset page? | As facet lines, the same way a PNG's `Width` and `Height` show. The asset page already lists every facet the server returns, with its label, grouped digits and unit. | Evidence: `openspec/specs/asset-page/spec.md` |
| D4 | Who writes `image.width` and `image.height` for a FITS frame? | The astro Operator lists both facets in its own `writes()` list, as #600 did for `image.file-size`: no grant mechanism, no `plugin-abi` change, no ADR. The `asset-facets` requirement "An Operator writes only the facets it declares" already makes that list the Operator's grants for a compiled-in pack; approving grants per install belongs to #361. | User |
| D5 | Which `NAXIS` values give a width and height? | `NAXIS` must be 2 or more. Width is `NAXIS1`, height is `NAXIS2`; further axes, such as `NAXIS3` of an RGB cube, are ignored. `NAXIS` below 2, a missing or non-integer `NAXIS1` or `NAXIS2`, or a length of 0 is a malformed header. | Assumption |
| D6 | What failure message does a run show? | `the FITS header could not be read` for a malformed or unreadable header, as the image pack words it for its formats; `the stored file could not be read` when reading the stored bytes fails. | Assumption |
| D7 | Does the glossary define *header card*? | Yes: "one 80-character line of a FITS header that holds a keyword and, for most keywords, a value and a comment", under Assets and processing, committed on this branch. | Assumption |

## Changes from the story

None

Confirmed by user: yes

## Story

#603 fits-capture-facts — a FITS frame shows its filter, object, frame type, camera and capture time.
https://github.com/sidereal-io/sidereal/issues/603

## Decisions

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | Is #603 one story, or do the timestamp type and capture time split into a new story blocked by #603? | One story. Both types go through the same files (plugin contract, core's check, API, page check), and one `astro.read-header` run reads all five keywords. A split would repeat that work in two pull requests. | Assumption |
| D2 | Which names, labels and units do the five new facet schemas have? | `astro.fits.filter` `Filter`, `astro.fits.object` `Object`, `astro.fits.frame-type` `Frame type` and `astro.fits.camera` `Camera`, all text. `astro.fits.capture-time` `Capture time`, a timestamp: when the exposure started, as `DATE-OBS` records it. All have an empty unit, describe the Asset version, and are at schema version 1. `astro.read-header` lists them as facets it writes, after the four exposure facts. | Assumption |
| D3 | What does core accept as a text value, from any Operator? This is the bound against hostile headers. | 1 to 256 characters, with no control characters (U+0000 to U+001F and U+007F to U+009F). Core refuses any other text value and fails the run, as it refuses a decimal that is not finite. Core never truncates. | Assumption |
| D4 | How does `astro.read-header` read a text keyword (`FILTER`, `OBJECT`, `IMAGETYP`, `INSTRUME`)? | Only a quoted FITS string counts: `'...'`, where `''` is one quote and a `/` inside the quotes is part of the value. Spaces at the start and end are removed, so `' Ha'` and `'Ha'` give the same filter. The fact gets no value, and the run still succeeds, when the value is not quoted, the string is empty or only spaces, or it holds a byte outside printable ASCII (0x20 to 0x7E). The first card of a keyword counts. Spellings are recorded as written, with no normalising. | Assumption |
| D5 | What is a timestamp value in the contract and the API? | A UTC instant with millisecond precision, from year 1 to year 9999. `GET /api/assets/{id}` returns it with `type` `timestamp` and the value as RFC 3339 text in UTC that ends in `Z`, such as `2026-12-19T21:04:33.120Z`. A text facet returns `type` `text` and a JSON string. | Assumption |
| D6 | Which `DATE-OBS` forms give a capture time? | `YYYY-MM-DDThh:mm:ss`, quoted as FITS requires, with an optional fraction of any length (cut to milliseconds, not rounded) and an optional `Z`. It is read as UTC, and `TIMESYS` is ignored. The fact gets no value, and the run still succeeds, for a date with no time, the old `DD/MM/YY` form, a date or time that does not exist (such as `2026-02-30` or `25:00:00`), or an unquoted value. | Assumption |
| D7 | How does the asset page show the new values, and what does it accept? | Text shows as written, as literal text in the mono face, and wraps when long. A capture time shows as `2026-12-19 21:04:33 UTC`, with the fraction of a second cut, not rounded. The page treats the answer as not a valid Asset when a `text` facet's value is not a string, a `timestamp` facet's value is not valid RFC 3339 UTC text, or a type is not count, decimal, text or timestamp. | Assumption |
| D8 | Do frames already in the library get the new facts? | No. Only frames uploaded after this change get them, as with #601 and #602. Reading stored frames again needs a way to reprocess them, which is outside this story. | Assumption |
| D9 | Does this story change the order of facts on the asset page? | No. The page keeps the server's order by facet name, as #602 did. A fixed display order is a later story. | Assumption |

## Changes from the story

- **Narrowed:** the text bound in the story's scope is 1 to 256 characters with no control characters, checked by core for every Operator (D3). The header reader accepts printable ASCII only (D4).
- **Narrowed:** `DATE-OBS` is read in one ISO 8601 form, as UTC, and `TIMESYS` is ignored (D6). Other forms give no capture time.
- **Added:** `GET /api/assets/{id}` returns the value types `text` and `timestamp`, and a timestamp's value is RFC 3339 text (D5). The story did not name the wire form.
- **Added:** `server/crates/server/src/assets.rs` and the `fits-frames` spec change too, for D5 and D2. Neither is in the packet's changed paths.

The story's size stands; nothing is split out (D1). The issue thread holds only the `lets-go` claim comment.

Confirmed by user: yes

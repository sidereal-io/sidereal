## Story

#602 fits-exposure-facts — a FITS frame shows its exposure time, sensor temperature, gain and offset.
https://github.com/sidereal-io/sidereal/issues/602

## Decisions

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | Which FITS keywords give each fact, and which wins when two are present? | Exposure time: `EXPTIME`, then `EXPOSURE`. Sensor temperature: `CCD-TEMP` only, because `SET-TEMP` is the cooler's target, not a reading. Gain: `GAIN`. Offset: `OFFSET`. When the first keyword in a list has a card, it decides, and the reader does not fall through to the next. A gain is recorded as written, with no unit, even when older CCD software wrote electrons per ADU there. | Assumption |
| D2 | What happens when a keyword is present but its value cannot be used, such as `abc`, a card without `= `, or a negative exposure? | The Operator proposes nothing for that fact only. The run still succeeds with the width, height and other facts, because core stores nothing from a failed run. | Assumption |
| D3 | Do gain and offset use the new decimal type or the existing count type? | Decimal, for all four facts, so a header such as `GAIN = 1.5` still gives a value and only one new type needs testing. | Assumption |
| D4 | How does the asset page show a decimal value, such as `CCD-TEMP = -9.899999618530273`? | Up to 6 significant digits, with trailing zeros dropped and commas grouping thousands: `-9.9`, `0.5`, `300`, `0.00005`, `1,234.5`. Counts keep every digit. `GET /api/assets/{id}` adds each facet's value type, so the page tells decimals from counts and keeps its strict check on counts. | Assumption |
| D5 | Which facet names, labels and units? | `astro.fits.exposure-time`, label `Exposure time`, unit `seconds`. `astro.fits.sensor-temperature`, label `Sensor temperature`, unit `°C`. `astro.fits.gain`, label `Gain`, no unit. `astro.fits.offset`, label `Offset`, no unit. All describe the Asset version, at schema version 1. `seconds` is spelled out to match `bytes` and `pixels`. | Assumption |
| D6 | Does this story change the order of facts on the asset page? | No. The page keeps the server's name order, which the `asset-page` spec sets. A fixed order is left to a later story. | Assumption |
| D7 | Do frames already in the library get the new facts? | No, only frames uploaded after this change, as #601 did. Re-reading stored frames needs a reprocessing mechanism outside this story's scope. | Assumption |

## Changes from the story

- **Added:** `GET /api/assets/{id}` returns each facet's value type (D4). The story did not name this. The asset page needs it to format a decimal differently from a count.
- **Narrowed:** the "short documented list" of keywords is the list in D1. Gain and offset carry no unit (D5).

The story's size stands; nothing is split out. The issue thread holds only the `lets-go` claim comment.

Confirmed by user: yes

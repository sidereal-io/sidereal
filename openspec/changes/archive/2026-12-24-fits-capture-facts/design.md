## Context

- **The contract has two value types.** In
  `server/crates/plugin-abi/src/lib.rs`, `FacetType` is `Count` or
  `Decimal`, and `FacetValue` is `Integer(i64)` or `Decimal(f64)`.
  `FacetValue` derives `Clone, Copy, Debug, PartialEq`. `ABI_VERSION` is
  5, and its doc comment lists what each version added. `plugin-abi` has
  no dependencies.
- **Core checks, stores and reads by type.** In
  `server/crates/core/src/operations.rs`, `check_facets` matches
  `(FacetType, FacetValue)` pairs and moves `proposal.value` out of a
  borrow, which works only while `FacetValue` is `Copy`. `type_text`
  writes the type name into `facet_schemas.value_type`. `json()` makes
  the JSON that core stores in `facet_values.value`, and
  `FacetEntry::json_value()` returns the same JSON to the API.
  `Database::facets` treats any stored value that does not fit its type
  as a damaged database (`DatabaseError::Schema`).
- **The database needs no change.** `facet_values.value` is JSONB that
  must not be JSON `null`, and `facet_schemas.value_type` is free text
  that core checks (ADR-017).
- **The server already copies the type and value.** `read` in
  `server/crates/server/src/assets.rs` builds each entry from
  `facet.value_type()` and `facet.json_value()`. New types reach the API
  with no change there.
- **The header reader cuts every value at the first `/`.**
  `header::read_values` returns, per keyword, the bytes after `= ` up to
  the first `/`. A FITS string such as `'L/R'` holds a `/`, so the cut
  must move out of the reader and into the number readers.
- **The page knows counts and decimals only.** `Fact` in
  `web/src/AssetPage.tsx` has `value: number`. `fits()` refuses any type
  but `count` and `decimal`. The CSS for `.asset-fact dd` already keeps
  spaces (`white-space: pre-wrap`) and wraps at any character
  (`overflow-wrap: anywhere`), for an unknown media type.
- **No date and time library is in the workspace.** `Cargo.lock` holds
  neither `chrono`, `time` nor `jiff`.

## Goals / Non-Goals

**Goals:**

- Two types carried through every layer on the path #602 made: contract,
  check, storage, reader, API, page.
- One bound on text, in core, that holds for every Operator, and a
  refusal reason that never echoes the refused text.
- A timestamp type whose values are always valid, so no layer on the
  write path after the Operator has to check a calendar date again. A
  reader of the stored or API text still checks it.
- `astro.read-header` keeps one walk of the header for all its keywords.

**Non-Goals:**

- FITS long strings (`CONTINUE` cards), `TIMESYS` conversion, `MJD-OBS`,
  `DATE-END` and any keyword not in D2.
- Normalising spellings, such as `LIGHT` and `Light Frame` (D4).
- A time zone or local time on the page (D7).
- Facts for frames already stored (D8), and a fixed order of facts (D9).

## Test Seams

- **Primary test seam:** the server's upload tests in
  `server/crates/server/tests/assets.rs`, module `fits_upload`
  (`frame_with`, `upload_settled`, `read_asset`). They drive an upload
  through the real goal, core, PostgreSQL and the API, and observe the
  `facets` JSON.
- **Existing seams reused:**
  - `Registry::execute_operator` in
    `server/crates/packs/astro/tests/header.rs` (`frame`, `card`, `line`),
    for the string and date rules, which need many header variants. A
    byte-level frame builder is added there for bytes outside ASCII.
  - Core's operation tests in `server/crates/core/src/operations/`
    (`refuses.rs`, `stores.rs`, with `fixture.rs`'s `Scripted`
    Operators), for the text bound and the stored round trip.
  - The unit tests in `server/crates/plugin-abi/src/lib.rs`, for the
    timestamp's calendar and range checks, its text form and the
    `ABI_VERSION` bump.
  - `web/src/AssetPage.test.tsx`, for the facet check and the format,
    and its `AssetPage.css` block, for the wrap rule.

## Scrutiny Tier & Blast Radius

- **Tier:** high
- **Blast radius:** the public plugin contract gains two types, two
  values and a new public type, and `FacetValue` loses `Copy`. Core's
  proposal check and facet reader change, and core now bounds text that
  comes from untrusted files. Stored rows gain two value forms. The astro
  pack's header reader changes how it cuts values. The asset page's
  validation and format change. No migration, authorization or new
  dependency.

## Decisions

### 1. The contract adds `Text(String)` and `Timestamp(Timestamp)`

`FacetType` gains `Text` and `Timestamp`. `FacetValue` gains
`Text(String)` and `Timestamp(Timestamp)`. `FacetValue` keeps
`Clone, Debug, PartialEq` and drops `Copy`, because `String` is not
`Copy`. `ABI_VERSION` goes to 6, with the doc line "`6`: a facet can be a
text or a timestamp, and `FacetValue` is no longer `Copy`".

The contract does not check the text bound. Core does (Decision 3), so
the bound holds for every Operator, first-party or not, and lives in one
place.

- Why `String` and not `&'static str` or `Box<str>`: an Operator builds
  the value at run time from file bytes, and `String` is what it has.
- Rejected: a `Text` newtype that checks the bound when made. It would
  make the bound part of the third-party contract, so any change to it
  would be an ABI change. D3 puts the bound in core.

### 2. A timestamp is a checked count of milliseconds

`plugin-abi` adds a public `Timestamp`: a struct with one private `i64`,
the milliseconds since 1970-01-01 00:00:00 UTC. It derives
`Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash`. Only these
make one, and each gives `None` for a date or time that does not exist or
is outside 0001-01-01 00:00:00.000 to 9999-12-31 23:59:59.999:

- `Timestamp::from_utc(year: i32, month: u8, day: u8, hour: u8, minute: u8, second: u8, millisecond: u16) -> Option<Timestamp>`.
  It checks month 1 to 12, the day against the month's length with the
  Gregorian leap rule, hour 0 to 23, minute and second 0 to 59 (no leap
  second), and millisecond 0 to 999.
- `Timestamp::from_unix_millis(i64) -> Option<Timestamp>`, for the range
  `-62_135_596_800_000..=253_402_300_799_999`.

It also has `unix_millis(&self) -> i64`, `Display`, which writes the one
text form `YYYY-MM-DDThh:mm:ss.sssZ`, and `FromStr`, which reads only that
form, as `Display` writes it, and refuses everything else. The calendar
arithmetic is Howard Hinnant's `days_from_civil` and `civil_from_days`,
about 30 lines, with no dependency. `Display` splits the milliseconds
into days and the time of day with `div_euclid(86_400_000)` and
`rem_euclid(86_400_000)`, so an instant before 1970 that is not at
midnight, such as `1969-12-31T23:59:59.999Z` (`unix_millis()` -1), writes
correctly.

`FromStr::Err` is a new public `TimestampParseError`, a unit struct that
derives `Clone, Copy, Debug, PartialEq, Eq` and implements `fmt::Display`
(`not a UTC timestamp of the form YYYY-MM-DDThh:mm:ss.sssZ`) and
`std::error::Error`, as the contract's other error types do. It holds no
part of the input.

- Why: a `Timestamp` cannot hold an invalid value, so core's check is a
  type match, and the reader, the API and the page never meet a 30
  February. The astro pack depends only on `plugin-abi`, so the calendar
  check must live there or be written twice.
- Why milliseconds in an `i64`: D5 fixes the precision. The value is
  `Copy`, ordered and compact.
- Rejected: `chrono`, `time` or `jiff` in `plugin-abi`. Each would put a
  third-party type and its release cycle into the public contract, for
  arithmetic that fits in 30 lines.
- Rejected: public fields (year, month, …) on the value. Every user would
  have to check them again.

### 3. Core bounds text and refuses without echoing it

`check_facets` borrows each value (`&proposal.value`) and accepts:

- `(Text, Text(s))` when `s` holds 1 to 256 `char`s and no `char` for
  which `char::is_control()` is true. That method is true exactly for
  U+0000 to U+001F and U+007F to U+009F, the range D3 names.
- `(Timestamp, Timestamp(_))` always, since the contract made it valid.

A text outside the bound fails the run with
`facet <name> is a text of 1 to 256 characters with no control characters`.
The reason never holds the value, so a hostile header cannot put its text
into `operation_runs.reason` either. A value of the wrong kind fails with
`facet <name> is a <type>, not a <kind>`, with the names `type_text`
writes, such as `facet astro.fits.filter is a text, not a timestamp`. The
two existing count and decimal messages stay as they are.

- Why count `char`s: D3 counts characters, and a `char` is a Unicode
  scalar value. A byte bound would refuse 200 accented letters that a
  person reads as 200 characters.
- Rejected: trimming, or cutting at 256. D3 says core never changes a
  value. An Operator that wants a shorter value cuts it itself.

### 4. Text and timestamps are JSON strings in storage and in the API

`json()` stores `Text(s)` as the JSON string `s`, and `Timestamp(t)` as
the JSON string `t.to_string()`, such as `"2026-12-19T21:04:33.120Z"`. As
for counts and decimals, the stored JSON and the API's `value` are the
same JSON. `type_text` writes `text` and `timestamp`.

`Database::facets` reads them back strictly:

- `"text"`: `value.as_str()` that passes the bound of Decision 3.
- `"timestamp"`: `value.as_str()` parsed with `Timestamp::from_str`.

Anything else stays a damaged database (`DatabaseError::Schema`), as for
counts and decimals.

- Why one fixed-width text form for timestamps: it is RFC 3339 in UTC, so
  every client can parse it. With four year digits and three fraction
  digits it sorts by time as text, so a later expression index on the
  text `(value #>> '{}')`, which is immutable, serves sorting and range
  queries. A query can still read it with `(value #>> '{}')::timestamptz`,
  but that cast depends on the session's settings, so PostgreSQL does not
  allow it in an index.
- Rejected: storing milliseconds as a JSON number and formatting only in
  the API. Stored rows and API values would differ, and the rows would be
  unreadable by a person.
- Rejected: a separate `TIMESTAMPTZ` column. It needs a migration, and it
  breaks the one-JSONB-value row of ADR-017.

This choice fixes how a timestamp looks in the public contract and in
stored rows. The ADR step records it.

### 5. The header reader returns raw values, and each reader cuts its own

`header::read_values` keeps its signature and its `Value` type, but
`Some(Some(bytes))` now holds every byte after `= `, from byte 11 to byte
80, with nothing cut. `whole_number` and `decimal` first cut at the first
`/`, as `read_values` did, so the axis and exposure behavior does not
change.

`header::string(value: &[u8]) -> Option<String>` reads a FITS string:

1. Skip spaces. The next byte must be `'`.
2. Walk the bytes after it. `''` adds one `'`. A single `'` ends the
   string. Any byte outside 0x20 to 0x7E gives `None`. No closing quote
   before the card ends gives `None`.
3. After the closing quote, skip spaces. The rest must be empty or start
   with `/`. Anything else, such as `'Ha' x`, gives `None`.
4. Remove the spaces at both ends of the string. An empty result gives
   `None`.

The bytes are printable ASCII, so the result is valid UTF-8 and always
within core's bound: one card holds at most 68 bytes of string.

`header::date_obs(value: &[u8]) -> Option<Timestamp>` takes `string`'s
result and checks, on bytes:

1. Exactly `dddd-dd-ddTdd:dd:dd` for the first 19 bytes, `d` a digit.
2. Then optionally `.` and one or more digits.
3. Then optionally `Z`, and nothing more.

It takes the milliseconds from the first three fraction digits, padding
on the right (`.12` gives 120, `.123999` gives 123), and calls
`Timestamp::from_utc`, which refuses a date or time that does not exist,
second 60 and year 0. It ignores `TIMESYS` (D6).

- Why: the FITS standard says a string runs from quote to quote with
  `''` for a quote, and that only spaces or a comment follow it. Junk
  after the closing quote means the card is not the string we expect, so
  the fact gets no value. This rule is what "the value is not quoted" in
  D4 means for a card that starts with a quote.
- Rejected: decoding the card as text. The reader works on bytes, so a
  byte above 0x7E in a comment still changes nothing.

### 6. The astro pack declares five schemas and widens `astro.read-header`

`AstroPack::register` declares the five schemas of D2 before it registers
`ReadHeader`, each with an empty unit, version 1 and
`FacetScope::AssetVersion`. New public constants name them:
`FILTER_FACET`, `OBJECT_FACET`, `FRAME_TYPE_FACET`, `CAMERA_FACET` and
`CAPTURE_TIME_FACET`. `ReadHeader::writes()` lists the six existing
facets, then these five, in that order.

`HEADER_KEYWORDS` gains `FILTER`, `OBJECT`, `IMAGETYP`, `INSTRUME` and
`DATE-OBS`, so one `read_values` call still reads the whole header once.
After the exposure facts, `ReadHeader::run` proposes each text fact whose
first card gives a `header::string`, as `FacetValue::Text`, and the
capture time when `header::date_obs` gives one, as
`FacetValue::Timestamp`. An axis failure still fails the whole run first,
so a failed run proposes nothing.

### 7. The page parses each type, then formats it

`Fact` in `web/src/AssetPage.tsx` becomes a union keyed by `type`:
`count` and `decimal` with a `number`, `text` with a `string`, and
`timestamp` with the `string` to show. `fits()` and `facts()` accept:

- `text` when the value is a string.
- `timestamp` when the value matches
  `^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(\.\d+)?Z$` and the
  fields name a date and time that exists: year 1 to 9999, month 1 to 12,
  a day within the month with the Gregorian leap rule, hour 0 to 23,
  minute and second 0 to 59. The page keeps
  `` `${date} ${time} UTC` `` from the matched groups, so it never
  converts through `Date` and a browser's time zone cannot touch it.

`Details` shows a text value as a React text child, so markup stays
literal. The existing `.asset-fact dd` rules keep spaces and wrap at any
character. Its CSS comment names text values beside media types.

- Why the page checks the calendar too: D7 refuses a timestamp that is
  not valid RFC 3339 UTC text, and `2026-02-30` is not valid. The regex
  alone would pass it.
- Rejected: `new Date(value)`. It accepts many forms that are not RFC
  3339, it changes years 0 to 99, and formatting it needs a time zone.

**Design tokens added:** none. The text and timestamp lines use the same
elements and classes as a count line.

### 8. Tests build frames in memory

The astro tests extend the header builders in `tests/header.rs`. A new
byte-level builder makes the frames with bytes 0x09, 0x7F and 0xE9. The
server's `fits_upload` tests build `light.fits` with `frame_with` and the
five cards. No new committed fixture: the sample frame stays as it is.

Today `card` in `tests/header.rs` and `frame_with` in
`server/tests/assets.rs` write `{keyword:<8}= {value:>20}` and then 50
spaces, so a value longer than 20 bytes, such as
`'2026-12-19T21:04:33.12'`, makes a card longer than 80 bytes. Both
builders change to pad each card to exactly 80 bytes, and `frame_with`
asserts that each card is 80 bytes, as `frame_of_cards` already does.

`header_skips_other_cards_between_the_axis_cards` puts the card
`DATE-OBS= '2026-12-19T22:00:00'` between the axis cards, and its
`dimensions` helper asserts exactly two proposals. Once
`astro.read-header` reads `DATE-OBS`, that frame also gives a capture
time, so the test changes to assert the width, the height and the
capture time 2026-12-19 22:00:00.000 UTC.

## Risks / Trade-offs

- [Rolling the server back after text or timestamp values are stored
  makes every Asset with one unreadable: the old reader treats `text`
  and `timestamp` as a damaged database and answers 503] → Roll back
  only together with a statement that removes those values:
  `DELETE FROM public.facet_values v USING public.facet_schemas s WHERE s.name = v.facet AND s.version = v.schema_version AND s.value_type IN ('text', 'timestamp');`
  The Migration & Rollback section repeats it.
- [A browser tab still running the old page rejects a frame with a text
  or timestamp fact] → The page and the server ship in one build; a
  reload loads the new page. No other client reads
  `GET /api/assets/{id}`.
- [Dropping `Copy` from `FacetValue` breaks a third-party pack that
  copied a value] → No third-party pack exists, the contract is unfrozen
  until M2, and `ABI_VERSION` 6 records the change.
- [`DATE-OBS` is read as UTC even when `TIMESYS` names another time
  scale, so a TAI frame's capture time is about 37 seconds off] → D6
  accepts this. Capture software writes UTC in practice, and grouping by
  night does not need seconds.
- [A FITS long string (`CONTINUE`) shows only its first card's part, with
  the `&` that marks it continues] → Filter, object, frame type and camera
  names fit one card in practice. Reading `CONTINUE` is a later story
  if a frame needs it.
- [A text value with an invisible or right-to-left character, such as
  U+202E, passes core's bound from a future Operator] → The astro pack
  accepts printable ASCII only. The page shows text as literal text in
  its own line, so such a character cannot reach markup. A stricter
  bound would be a spec change.
- [Core's text bound of 1 to 256 characters with no control characters
  holds for every Operator, so a later pack that reads a longer or
  multi-line text, such as an image description or a FITS `CONTINUE`
  string, cannot store it as a text facet] → That pack's story widens the
  bound in the `asset-facets` spec or adds a type. Widening the bound
  later keeps every stored row valid; narrowing it would make stored rows
  unreadable, so the bound starts narrow.
- [`openspec validate --strict` warns about the `issue_kind` key that
  Let's Spec writes into `.openspec.yaml`, and `check-openspec` fails on
  any warning] → This is a tool conflict, not part of the change. The
  build step reports it if it still fails at the gate.

## Migration & Rollback

- **Deploy:** no database migration. The new build writes `text` and
  `timestamp` schema rows the first time a frame's header run proposes
  one.
- **Existing data:** stored counts and decimals read as before. Frames
  already in the library get no new facts (D8).
- **Rollback:** before starting the previous build, remove the text and
  timestamp values with the `DELETE` statement in Risks / Trade-offs. The
  schema rows can stay: the old build never reads a schema row on its
  own. Open browser tabs must reload after the rollback, as after a
  deploy.

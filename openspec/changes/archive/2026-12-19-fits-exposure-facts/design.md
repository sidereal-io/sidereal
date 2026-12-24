## Context

- **The contract has one value type.** In `server/crates/plugin-abi/src/lib.rs`,
  `FacetType` has only `Count` and `FacetValue` has only `Integer(i64)`.
  `FacetValue` derives `Copy` and `Eq`, and so do the types that hold it
  through `PartialEq, Eq` derives: `FacetProposal` and `OperatorProposals`.
  `ABI_VERSION` is 4; its doc comment lists what each version added.
- **Core checks, stores and reads counts only.** In
  `server/crates/core/src/operations.rs`, `check_facets` matches
  `(FacetType, FacetValue)` pairs, `type_text` writes `"count"` into
  `facet_schemas.value_type`, and `json()` turns a value into
  `serde_json::Value`. `Database::facets` reads each row back and treats any
  type but `"count"`, or a count out of range, as a damaged database
  (`DatabaseError::Schema`). `FacetEntry.value` is an `i64`.
- **The database needs no change.** `facet_values.value` is JSONB and
  `facet_schemas.value_type` is free text that core checks (ADR-017).
- **The server copies each entry.** `read` in
  `server/crates/server/src/assets.rs` builds each `facets` entry from
  `FacetEntry` as `name`, `label`, `value` and `unit`.
- **`serde_json` parses floats best-effort.** The workspace uses
  `serde_json = "1"` with no features. Without its `float_roundtrip`
  feature, parsing a float can land one unit in the last place away from
  the value that was written. sqlx decodes JSONB with `serde_json`.
- **The astro pack declares no facet schema yet.** Its operators write the
  image pack's facets. `header::read_values` returns, for each wanted
  keyword, `Option<Vec<u8>>`: `None` for both "no card" and "a card
  without `= `". `header::whole_number` trims spaces only.
- **The asset page accepts counts only.** `facts()` in
  `web/src/AssetPage.tsx` rejects the whole answer when a value is not a
  safe whole number of zero or more. `Details` formats every value with
  `new Intl.NumberFormat("en-US")`.

## Goals / Non-Goals

**Goals:**

- One decimal type, carried through every layer in the same shape the
  count uses, so the next type (#603) copies a finished path.
- A decimal written by an Operator reads back as the same `f64`, through
  PostgreSQL and the API.
- `astro.read-header` keeps one walk of the header for all eight
  keywords.

**Non-Goals:**

- Text and time values (#603), unit conversion, and any keyword beyond the
  brainstorm's D1 list.
- A fixed order of facts on the page (D6), and facts for frames already
  stored (D7).
- Specific failure reasons for a header (#607).

## Test Seams

- **Primary test seam:** the server's upload tests in
  `server/crates/server/tests/assets.rs` (`Instance`, `upload_settled`,
  `uploaded_ids`, `read_asset`). They drive an upload through the real
  goal, core, PostgreSQL and the API, and observe the `facets` JSON. The
  `fits_upload` module already builds frames in memory (`one_axis_frame`).
- **Existing seams reused:**
  - `Registry::execute_operator` in `server/crates/packs/astro/tests/header.rs`,
    for the keyword and value rules, which need many header variants.
  - Core's operation tests in `server/crates/core/src/operations/`
    (`stores.rs`, `refuses.rs`), for the check and the stored round trip,
    with test schemas of each type.
  - The Registry tests in `server/crates/plugin-abi/src/lib.rs`, for the
    `ABI_VERSION` bump.
  - `web/src/AssetPage.test.tsx` (`stubServer`, `asset`), for the facet
    check and the format. `web/src/Access.test.tsx` and
    `web/src/SignedIn.test.tsx` also stub `GET /api/assets/{id}` with
    facets, so their fixtures gain `type` too.

## Scrutiny Tier & Blast Radius

- **Tier:** high
- **Blast radius:** the public plugin contract (`plugin-abi`) gains a type
  and a value, and its derives change. Core's proposal check and facet
  reader change. The asset read response gains a field. The astro pack
  declares its first schemas, and the asset page's validation and format
  change. No migration, authorization or new dependency.

## Decisions

### 1. A decimal is an `f64` in the contract and a JSON number in storage

`plugin-abi` adds `FacetType::Decimal` and `FacetValue::Decimal(f64)`.
`FacetValue` keeps `Clone, Copy, Debug, PartialEq` and drops `Eq`, because
`f64` is not `Eq`. `FacetProposal` and `OperatorProposals` drop `Eq` too.
No public API needs `Eq` on them: tests compare with `assert_eq!`, which
needs only `PartialEq`. `ABI_VERSION` goes to 5, with a doc line: "`5`: a
facet can be a decimal, and a decimal value is an `f64`".

Core stores a decimal as a JSON number, through
`serde_json::Number::from_f64`. The server returns it as a JSON number,
and the page reads it as a JavaScript `number`, which is the same IEEE 754
double.

- Why: every layer already speaks doubles. FITS writes real values in
  decimal text that a double holds, capture software writes them from
  doubles (`-9.899999618530273` is a double printed in full), and JSON
  and JavaScript numbers are doubles. One representation end to end
  means no conversion and no loss after the Operator parses the card.
- Rejected: an exact decimal as text, such as `"-9.899999618530273"`.
  It keeps every written digit, but each client must parse it, a JSONB
  range query on it needs a cast, and the page would format text, not a
  number.
- Rejected: a scaled whole number, such as millikelvin or milliseconds.
  It fits `i64`, but each facet would need its own scale, and gain and
  offset have no natural one.
- Rejected: the `rust_decimal` crate in `plugin-abi`. It is a new
  dependency in the third-party contract, for precision no frame carries.

This choice fixes how a decimal is represented in the public contract and
in stored rows; the ADR step decides whether it needs a record.

### 2. Each type takes only its own kind of value

`check_facets` accepts `(Count, Integer(n))` when `0 <= n <= MAX_COUNT`,
and `(Decimal, Decimal(x))` when `x.is_finite()`. Every other pair fails
the run, with a reason that names the facet:

- `facet <name> is a count from 0 to 9007199254740991, not <n>` (as now)
- `facet <name> is a decimal, not <x>` for a value that is not finite
- `facet <name> is a count, not a decimal` and
  `facet <name> is a decimal, not a whole number` for the wrong kind

- Why: one rule per type keeps the check a plain match, and an Operator
  that means a decimal writes `Decimal(300.0)`. The spec says so (asset-facets,
  "A facet has one of two value types").
- Rejected: letting a decimal facet accept `Integer`. It saves an Operator
  one conversion, but makes the stored JSON a whole number or a float by
  accident of who wrote it.

### 3. Core reads a decimal back exactly

- Enable `serde_json`'s `float_roundtrip` feature in the workspace
  `Cargo.toml`. It is a feature of a dependency the server already has, so
  parsing a JSONB number gives exactly the double that was written.
- `Database::facets` reads `"decimal"` with `value.as_f64()` and keeps it
  only when it is finite. Anything else under `"decimal"` stays a damaged
  database, as for counts.
- `FacetEntry.value` becomes `FacetValue`, and `FacetEntry` drops `Eq`.
  `FacetEntry` gains `pub fn value_type(&self) -> &'static str`, which
  returns `"count"` or `"decimal"` from the value's kind, using the same
  `type_text` core writes into `facet_schemas`, and
  `pub fn json_value(&self) -> serde_json::Value`.

- Why: the spec promises that a decimal reads back as stored. Without
  `float_roundtrip`, `-9.899999618530273` could read as
  `-9.899999618530272`.
- Rejected: storing the decimal as text in the JSONB column to avoid the
  parse. It breaks the "a decimal's `value` is a JSON number" promise and
  numeric queries.

### 4. The asset read adds `type`

`read` in `server/src/assets.rs` builds each entry as
`{ "name", "label", "type": facet.value_type(), "value": facet.json_value(), "unit" }`.
The type comes from the value core read, which core checked against the
schema row's type, so the two cannot disagree.

- Why: the page needs the type to choose a format (D4), and the name
  `type` with the values `count` and `decimal` matches what
  `facet_schemas.value_type` holds.
- Rejected: the page guessing from `Number.isInteger(value)`. A decimal
  of 300 would then show as a count, and a count's strict check could not
  stay.

### 5. The astro pack declares four schemas and widens its header Operator

`AstroPack::register` declares the four schemas before it registers
`ReadHeader`, with the names, labels and units in D5, `FacetType::Decimal`,
version 1 and `FacetScope::AssetVersion`. New public constants name them:
`EXPOSURE_TIME_FACET`, `SENSOR_TEMPERATURE_FACET`, `GAIN_FACET` and
`OFFSET_FACET`. `ReadHeader::writes()` lists `WIDTH_FACET`, `HEIGHT_FACET`,
then the four, in that order.

`ReadHeader::run`:

1. Read `NAXIS`, `NAXIS1`, `NAXIS2`, `EXPTIME`, `EXPOSURE`, `CCD-TEMP`,
   `GAIN` and `OFFSET` in one `read_values` call.
2. Check the axes and fail exactly as now. A failed run proposes nothing.
3. Propose `image.width` and `image.height`.
4. For each fact, take the first of its keywords that has a card (D1).
   Parse that card's value with `header::decimal`. Drop an exposure time
   below zero (D2). Propose the rest as `FacetValue::Decimal`.

- Why: the header is walked once, and an axis failure still fails the
  whole run with the existing message, so #601's behavior is unchanged.

### 6. The header reader tells "no card" from "no value"

`read_values` returns `Vec<Option<Option<Vec<u8>>>>`: the outer `None`
means no card had the keyword; `Some(None)` means the first card had no
`= ` in bytes 9 and 10; `Some(Some(bytes))` holds the value text up to any
`/`. The axis code calls `.flatten()` and behaves as before.

`header::decimal(value: &[u8]) -> Option<f64>`:

1. Trim the space byte (0x20) from both ends, as `whole_number` does.
2. Check the grammar on bytes: an optional `+` or `-`; digits with at most
   one `.` and at least one digit; then optionally `E`, `e`, `D` or `d`,
   an optional `+` or `-`, and one or more digits. Anything else gives
   `None`.
3. Replace a `D` or `d` with `E`, parse with `str::parse::<f64>`, and keep
   the result only when it is finite.
4. Add `0.0`, so `-0.0` becomes `0.0` and never shows as `-0`.

- Why: checking the grammar first matters, because Rust's `f64` parser
  also accepts `inf`, `NaN` and `infinity`, which FITS does not. `D` is
  the FITS standard's double-precision exponent letter.
- Rejected: a FITS crate. As in #601's design, it would be a new
  dependency for a few values the pack reads through `AssetContext`.

### 7. The page checks the type, then formats by it

`Fact` in `web/src/AssetPage.tsx` gains `type: "count" | "decimal"`.
`facts()` accepts an item only when `type` is `"count"` and the value is a
safe whole number of zero or more, or `type` is `"decimal"` and
`Number.isFinite(value)`. `Details` formats a count with the existing
`numbers` and a decimal with
`new Intl.NumberFormat("en-US", { maximumSignificantDigits: 6 })`, which
drops trailing zeros and groups thousands. A decimal whose size is `1e21`
or more, or below `1e-6` and not zero, uses the same options with
`notation: "scientific"` (`1E300`). The page adds `0` to a decimal before
it formats it, so `-0` shows as `0`.

- Why: `Intl.NumberFormat` already gives the spec's output for every
  example (`-9.9`, `0.00005`, `1,234.5`, `123,457`), with no new code to
  round by hand.
- Why scientific notation at the extremes: core and the page accept any
  finite double, so a damaged header card such as `EXPTIME = 1E300` would
  otherwise print 401 characters in the 300px details column. The bounds
  are where JavaScript's own number-to-text switches to exponent form.
- Why `+ 0` on the page too: the astro pack never proposes `-0`, but
  another Operator may, and `Intl.NumberFormat` prints it as `-0`.

**Design tokens added:** none. The decimal line uses the same elements
and classes as a count line.

### 8. Tests build frames in memory

The astro tests extend the header builder in `tests/header.rs` with the
new cards. The server's `fits_upload` tests build `light.fits` from the
sample frame's header plus the four cards. No new committed fixture: the
sample frame stays as it is, and its upload scenario still has no
`astro.fits.` facet.

## Risks / Trade-offs

- [Rolling the server back after decimals are stored makes every Asset
  with one unreadable: the old reader treats `"decimal"` as a damaged
  database and answers 503] → Roll back only together with a statement
  that removes those values:
  `DELETE FROM public.facet_values v USING public.facet_schemas s WHERE s.name = v.facet AND s.version = v.schema_version AND s.value_type = 'decimal';`
  The Migration & Rollback section repeats it.
- [A browser tab still running the old page rejects a frame with a
  decimal fact, and shows `The image could not be loaded.`] → The page and
  the server ship in one build; a reload loads the new page. No other
  client reads `GET /api/assets/{id}`.
- [After a rollback, a tab still running the new page rejects every Asset
  with any facet, because the old server sends no `type`] → A reload
  loads the old page. The Migration & Rollback section says so.
- [Dropping `Eq` from `FacetValue`, `FacetProposal` and
  `OperatorProposals` breaks a third-party pack that relied on it] → No
  third-party pack exists, the contract is unfrozen until M2, and
  `ABI_VERSION` 5 records the change.
- [A double cannot hold every decimal a header writes exactly, so
  `0.1` is stored as the nearest double] → The page shows 6 significant
  digits, and the API prints the shortest text that reads back as the
  same double, so `0.1` still reads as `0.1`.
- [`float_roundtrip` makes float parsing about twice as slow] → Only facet
  reads parse floats, a handful per Asset.
- [Older CCD software writes electrons per ADU under `GAIN`, so gains
  from different cameras are not comparable] → D1 records the value as
  written, with no unit. Matching calibration frames compares a frame
  with frames from the same camera.

## Migration & Rollback

- **Deploy:** no database migration. The new build writes `decimal`
  schema rows the first time a frame's header run proposes one.
- **Existing data:** stored counts read as before. Frames already in the
  library get no new facts (D7).
- **Rollback:** before starting the previous build, remove the decimal
  values with the `DELETE` statement in Risks / Trade-offs. The schema
  rows can stay: the old build never reads a schema row on its own.
  Open browser tabs must reload after the rollback, as after a deploy.

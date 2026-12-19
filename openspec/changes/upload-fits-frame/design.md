<!-- Plain language: Help the next implementer find the approach, understand the choices and act on the plan. Explain necessary technical terms. Put each risk beside its mitigation and each open question beside the decision it affects. -->

## Context

- **Upload runs one Source by id.** `server/crates/server/src/assets.rs`
  passes `MANUAL_UPLOAD` to `core::ingest::ingest` through
  `IngestRequest.source`. `ingest` calls `Registry::execute_source(id, …)`
  and maps `ExecutionError::Refused(reason)` to `IngestError::Refused`,
  which the route answers as 415 with that reason. `plugin-abi` has no call
  that tries more than one Source.
- **The production Registry registers the astro pack first**
  (`production_registry`), so registration order today puts `astro.fits`
  before `image.manual-upload`. The `astro.fits` Source is a stub that
  returns `SourceError::Unsupported`.
- **The image pack drives everything from one formats table**
  (`packs/image/src/formats/mod.rs`): recognition, each Operator's
  `accepts` list and the refusal `only PNG, JPEG and TIFF images are
  supported`.
- **Operators that do not accept a version's media type count as done**
  (ADR-019, processing-goals). So adding a FITS-only Operator to the
  `processed` goal leaves PNG, JPEG and TIFF goals unchanged, and the image
  pack's Operators leave a frame's goal unchanged. The goal's Operator list
  lives in code (`GoalPlan`), not in the database; a goal already
  `satisfied` is never run again.
- **One function builds every list entry.** `assets::entry()` feeds the
  list, the 201 and 409 answers and every Asset message (`announce.rs`).
  `read()` adds `media_type` on top of it today.
- **The web parses entries in one place.** `web/src/entry.ts` `toEntry()`
  is used by the list, the Asset messages and the 409 notice
  (`upload.ts`). `imageUrlOf()` turns `preview_url: null` into the original
  route. `Library.tsx`'s `applyEntry()` tells a preview from an original by
  comparing `imageUrl` with `originalUrl`.
- **Constraints:** `packs/astro` depends on `plugin-abi` only
  (`check-arch.sh`). `plugin-abi` is public but unfrozen until M2. Domain
  words such as FITS stay out of `core`.

## Goals / Non-Goals

**Goals:**

- One Registry call that offers a candidate to every Source in turn, so the
  upload route, and any later Source caller, never names a Source.
- A refusal sentence built from what the Sources declare, with no format
  list kept in `core` or `server`.
- The smallest working FITS Source: recognise, propose, refuse.
- A placeholder rule that the Library and the asset page share, so they
  cannot disagree about which Assets show `No preview yet.`

**Non-Goals:**

- Telling "not my format" from "my format, but I cannot take this file".
  #607 (fits-problem-reasons) needs that for compressed or malformed
  frames; see Open Questions.
- Sharing file-size code between packs. The astro Operator repeats about
  15 lines of the image pack's, because packs cannot depend on each other.
- Any change to the preview helper, the header Operator or the goal
  worker.

## Test Seams

- **Primary test seam:** the server's HTTP integration suite,
  `server/crates/server/tests/assets.rs`, which drives `POST /api/assets`
  and `GET /api/assets[/{id}]` against PostgreSQL with either the
  production Registry or a test Registry (`Library::with_registry`). It
  proves routing across Sources, the 415 sentence, `media_type` in every
  answer, and a frame's `image.file-size` facet and `satisfied` goal.
- **Existing seams reused:**
  - `server/crates/server/tests/events.rs` for the Asset message's field
    set.
  - `server/crates/packs/astro/tests/` (beside `registration.rs`) for the
    Source's byte rules and the fixture recipe, through the public
    `Registry`, as `packs/image/tests/recognition.rs` does for images.
  - `plugin-abi`'s own unit tests for format-name checks and the sentence's
    joining rules.
  - `web/src/Library.test.tsx`, `web/src/AssetPage.test.tsx` and
    `web/src/upload.test.ts` for the placeholder, the `FITS` name and the
    stricter entry check.

## Scrutiny Tier & Blast Radius

- **Tier:** high
- **Blast radius:** the public plugin contract (`plugin-abi`: a new
  `Source` method, a new Registry call, a new `RegistryError` variant,
  `ABI_VERSION` 4); `core` ingest; both packs; the server's upload route,
  goal plan and entry shape; the web's entry parser, Library and asset
  page; `DESIGN.md`. No database schema changes.

## Decisions

### 1. The Registry offers a candidate to each Source in turn

Add `Registry::execute_sources(candidate, log, cancelled) ->
Result<Accepted, ExecutionError>` to `plugin-abi`. It runs each Source in
registration order, each through a fresh `AssetContext` over the same
`Candidate` (reads are by offset, so no rewind is needed):

| A Source's outcome | What `execute_sources` does |
|---|---|
| Proposes an Asset | Returns `Accepted`, provenance naming that Source. Stops. |
| `SourceError::Refused(reason)` | Logs `refused: <reason>` under the Source's id; tries the next. |
| `SourceError::Unsupported` | Logs `cannot run yet` under the Source's id; tries the next. |
| `Failed`, a broken context rule, or no proposal | Returns that error. Stops. |
| Cancelled | Returns `Cancelled`. Stops. |

When every Source refused or passed, it returns
`ExecutionError::Refused(self.refusal())`. Its body reuses
`execute_source`'s per-run logic; `execute_source(id, …)` stays for pack
tests and for any caller that wants one named Source.

`execute_sources` takes `log: &mut dyn FnMut(&str, &str)` and calls it
with the Source's id and the line, so the server log still names the Source
that wrote it now that the caller no longer knows which Source ran.
`core::ingest` keeps today's `eprintln!("source {id}: {line:?}")`. The
Debug form escapes line breaks and control characters, so a Source cannot
write a line that reads as a separate log entry, such as a forged ADR-007
`security event:` line, through a log line or a refusal reason.

`core::ingest` drops `IngestRequest.source` and calls `execute_sources`.
Its error mapping stays as it is, so the server's `UploadError::Unsupported`
and its 415 body do not change shape. `core/src/operations/fixture.rs` and
the ingest tests stop passing a Source id; a test that needs one Source
registers only that Source.

- **Alternative: loop in `core::ingest`** over `source_ids()`. Rejected:
  every future caller (a watched folder, a CLI import) would repeat the
  loop and its pass-on rules. The Registry owns registration order.
- **Alternative: loop in the server.** Rejected for the same reason, and
  `core` would still take one id.
- **Alternative: a Source claims a file by a cheap `recognises()` check
  before `run`.** Rejected: two calls per Source, and a Source could claim a
  file and then refuse it, which needs the distinction #607 will design.

This is a decision about the public contract that later Sources build on.
[ADR-023: A File Goes to the First Source That Accepts It](../../../docs/decisions/ADR-023-first-source-that-accepts-a-file.md)
records it.

### 2. A Source names its formats; the Registry words the refusal

Add `fn formats(&self) -> &[&str] { &[] }` to the `Source` trait, a
provided method that names none. `register_source` copies the Source's
names once, beside the Source, as `register_operator` does for an
Operator's `accepts`. So a Source registered directly, as the server's
tests do, names its formats too. `register_pack` then checks the copied
names of each staged Source and refuses the pack with a new
`RegistryError::InvalidSource { source, reason }` when a name is empty,
starts or ends with a space (so a name made only of spaces is refused), or
holds a control character. `register_source` itself checks nothing, as
`register_operator` checks nothing; the checks guard the path a pack
takes. `Registry::formats()` returns every name in
registration order, each once. `Registry::refusal()` builds
`only <formats> files are supported`, joining two names with ` and ` and
three or more with `, ` and a last ` and `, or `no file format is
supported` when there is none. `ABI_VERSION` moves to `4`, with a line in
its doc comment.

The image pack's `ManualUpload::formats()` returns the names from its
`FORMATS` table; its own `unsupported()` reason stays and still appears in
the server log. The astro pack's Source returns `["FITS"]`.

- **Alternative: each Source's reason, joined.** Rejected by D8: Nova
  would read two sentences that each claim to be the whole list.
- **Alternative: a list in the server.** Rejected: it would go stale with
  every pack, and the server would own domain knowledge.
- **Alternative: a required method with no default.** Rejected: a Source
  that does not read a file's bytes, such as one that imports from another
  service, would have to return an empty list anyway, and every test Source would change
  for no gain.

### 3. Registration order: image pack, then astro pack

`production_registry` registers `ImagePack` before `AstroPack`, so the
sentence reads `PNG, JPEG, TIFF and FITS` (D8) and PNG, JPEG and TIFF keep
reaching the Source that handled them before. The two packs' signatures
cannot both match one file, so order changes no recognition result. A unit
test in `assets.rs` pins the order and the sentence.

### 4. The FITS Source reads 30 bytes

`astro.fits` reads the candidate's first 30 bytes through
`AssetContext::read_candidate`, looping until it has 30 or the candidate
ends. It refuses a candidate that ends before byte 30. It accepts when
bytes 1–10 are `SIMPLE  = ` and bytes 11–30 hold exactly one `T` and 19
space bytes (0x20). It compares bytes, never trims text, so a tab, a line
break or any other byte beside the `T` refuses the file. It proposes
`AssetProposal::new("image", "image/fits")` and otherwise refuses with
`only FITS files are supported`. A read error is `SourceError::Failed`.
The pack exports `pub const FITS_SOURCE: &str = "astro.fits"`.

The kind is `image`, like every other Asset today; a frame is an image
file. A new kind would change nothing Nova sees now and can be added when a
later epic needs to tell frames apart by kind.

### 5. The astro pack's file-size Operator writes `image.file-size`

The astro pack registers `astro.measure-file-size`, which accepts
`["image/fits"]`, writes `["image.file-size"]` and proposes
`candidate_size()`, as the image pack's `MeasureFileSize` does. It declares
no facet. ADR-008 asks for one schema per fact that any granted producer
may write, and the Operator's `writes` list is its grant: `register_pack`
checks the namespace of a declared schema, not of a written one, and core's
`check_facets` accepts a proposal for any registered schema the Operator
was granted. ADR-019 asks the pack that adds a format to add its own
Operators, so the image pack's file-size Operator stays unaware of FITS
(D14).

The astro pack names the facet in a constant of its own,
`FILE_SIZE_FACET = "image.file-size"`, because it cannot import the image
pack's. A unit test in `server/src/assets.rs` asserts that the astro and
image constants are equal, so a rename of the image pack's facet cannot
leave the astro Operator writing a schema nobody declares. The astro pack's
own tests run the Operator through `Registry::execute_operator`, as
`packs/image/tests/file_size.rs` does, and need no `image.file-size`
schema: `plugin-abi` does not check written schemas, and the pack never
takes a `sidereal-core` dependency, not even for tests. Core storing the
value, with its provenance, is tested in the server's `assets` tests
(task 3.3), where both packs are registered.

The `processed` goal's list in `Library::new` becomes
`image.measure-file-size`, `astro.measure-file-size`, `image.read-header`,
`image.make-preview`. The plate-solve stub stays out of the goal.

- **Alternative: a facet `astro.file-size` of the astro pack's own.**
  Rejected by ADR-008: every query and Selector on file size would have to
  know both names (its Alternative 1).
- **Alternative: the image pack's file-size Operator also accepts
  `image/fits`.** Rejected by ADR-019: the image pack would then know a
  format another pack adds.

### 6. `media_type` joins `entry()`

`assets::entry()` adds `"media_type": record.version.media_type`, placed
after `current_version_id`. `read()` stops adding it separately. The list,
both upload answers and every Asset message then carry it with no other
change (D13). `processing_messages` and `facets` stay on `read()` only.

### 7. One placeholder rule in `entry.ts`

`web/src/entry.ts` gains:

- `Entry.mediaType: string`, and `toEntry()` returns null when
  `media_type` is not non-empty text. The list, the Asset messages and the
  409 notice all go through `toEntry()`, so all three follow the stricter
  rule.
- `noPreviewYet(mediaType: string, hasPreview: boolean): boolean`, true only
  when `hasPreview` is false and `mediaType === "image/fits"`. A set of one
  media type keeps the rule in one line for a later story to widen (D12).
  Each caller says whether the Asset has a preview from what it already
  keeps, so `Entry` gets no `previewUrl` field.

`Library.tsx`'s `Picture` passes `entry.imageUrl !== entry.originalUrl` as
`hasPreview`, and renders `<p className="library-frame
library-broken">No preview yet.</p>` in place of the `<img>` when
`noPreviewYet` holds, so no request for the original starts.
`applyEntry()` is unchanged. For a frame with no preview, `imageUrl` still
equals `originalUrl`, so a later message with a preview replaces it, and
the card's key changes with `imageUrl`, so the card renders anew. A late
message with `preview_url: null` for the same version keeps the known
preview, as it does for any image, so `No preview yet.` cannot come back
over a preview. A Library test covers that late message for a frame.

`AssetPage.tsx`'s `Asset` gains `hasPreview: boolean`, set by `assetOf()`
to `asset.preview_url !== null` (`Asset` keeps no original address). It passes
`asset.hasPreview`,
renders `<p className="asset-broken">No preview yet.</p>` when
`noPreviewYet` holds, and renders no `Expand` control in that case (the
control already shows only for a loaded image). Its `formats` map gains
`"image/fits": "FITS"`.

- **Alternative: `imageUrl: string | null`, null for the placeholder.**
  Rejected: `applyEntry()` would read null as "a known preview" and keep
  the placeholder when a preview arrives.
- **Alternative: a server flag such as `displayable`.** Rejected in D13.

### 8. `DESIGN.md` gets the words; no new token

The Library section's last bullet and the Asset page section's
"cannot display" bullet each add that a frame with no preview yet shows
`No preview yet.` in the same 3:2 image box, `color-text-secondary` inside a
`color-border-hairline` edge. The Asset page's Format bullet adds
`image/fits` as `FITS`. Both placeholders reuse the existing broken-image
classes.

**Tokens added: none.** The placeholder uses the broken-image box's
existing tokens.

### 9. The fixture and its recipe test

`server/crates/packs/astro/tests/fixtures/mono-16-8x8.fits` is 5,760
bytes: one 2,880-byte header block holding the cards `SIMPLE` with value
`T`, `BITPIX` with 16, `NAXIS` with 2, `NAXIS1` with 8, `NAXIS2` with 8, and
`END`, in the standard fixed format (keyword left-aligned in bytes 1–8,
`= ` in bytes 9–10, value right-aligned to byte 30, so the first card
starts `SIMPLE  = ` and has `T` at byte 30), padded with spaces; then one 2,880-byte data
block holding 64 big-endian signed 16-bit samples, row by row, where the
sample at column `x` and row `y` (from 0) is `256 × (8y + x)`, padded with
zero bytes. The README gives this recipe and a table of files, as the image
pack's README does.

A test in `packs/astro/tests/` builds the bytes from the recipe and asserts
they equal the committed file, so the README cannot drift from the file. A
second test lists the folder and checks that the README names each file.
The server's integration tests read the file with `include_bytes!`.

## Risks / Trade-offs

- [A Source that refuses slowly now delays every upload of another format]
  → Sources run only until one accepts, the image pack runs first, and both
  first-party Sources read at most 30 bytes. A slow third-party Source is
  out of scope until third-party packs exist.
- [Changing `toEntry()` makes an older server's list invalid] → The web
  and the server ship together in one binary and one image; no mixed
  versions are supported.
- [A `Source` trait method is a public contract change] → `plugin-abi` is
  unfrozen until M2; the method has a default, and `ABI_VERSION` 4 records
  it.
- [The astro Operator writes a schema that the image pack declares; a
  Registry without the image pack has no `image.file-size`, so the run
  fails with `facet image.file-size has no registered schema`] → The
  production Registry always registers both packs, and the unit test in
  Decision 5 pins the shared name. A deployment that drops the image pack
  is out of scope until packs can be turned off.
- [A long joined refusal passes the web's 200-character limit for a 415
  reason, and the web then shows `its format is not supported.`] → Today's
  sentence is 49 characters. It nears 200 only with about 25 format names,
  which needs third-party packs. That story can shorten the sentence or
  raise the limit.
- [A frame shows `Done` with no picture] → D9 accepted it; `No preview yet.`
  says more is coming, and #604 adds the preview to the same goal.
- [#607 needs a Source to refuse a file it recognises with its own reason,
  which `execute_sources` currently drops] → Decision 1 keeps each reason
  in the log, and the Open Question below names the extension point.

## Migration & Rollback

No data migration. Existing goals that are `satisfied` are not run again;
goals not yet satisfied pick up the astro Operator, which does not accept
their PNG, JPEG or TIFF versions and so counts as done. No facet schema is
added.

Rollback: deploy the previous build. Frames already uploaded stay in the
library with media type `image/fits` and an `image.file-size` value. The
old build lists them; its asset page shows the format as `image/fits` and
loads the original, which the browser cannot show, so the card says
`This image could not be displayed.`. Their goals stay `satisfied`.

## Open Questions

- **How does a Source refuse a file it recognises?** #607 needs the upload
  to show a reason such as "tile-compressed FITS is not supported". One
  option is a new `SourceError` variant that stops `execute_sources` and
  returns that Source's reason. It does not change this change's specs,
  approach or tasks, because no Source in this change refuses a file it
  recognises.

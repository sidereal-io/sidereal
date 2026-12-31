---
id: adrs-adr027
date: 2026-12-30
status: proposed
title: 'ADR-027: Organize Packs by Domain and Share Format Readers'
description: 'A format reader interprets bytes. Each domain pack decides which operations it supports. The host connects them for one asset version at a time.'
---

# ADR-027: Organize Packs by Domain and Share Format Readers

## Context

An astrophotographer can save the same star field as a FITS file or a TIFF.
Today the astro pack reads FITS, and the image pack reads TIFF, JPEG
and PNG. A plate solver needs the stars in either image, while a preview
needs pixels suitable for display. A format reader turns bytes into
samples and describes their layout.
When only the pack that owns the reader can use it, another pack must
duplicate the parsing or depend on the first pack.

## Decision

**Organize packs by domain and give each format we decode one authoritative
reader that the host can reuse across packs.** Each Operator declares which
media types it accepts, independently of which Source recognized the file
or which module reads it. The host supplies the reader for the current
asset version through the run’s Asset context and keeps reader implementations
private.

## Consequences

### What this replaces

If accepted, this decision changes two rules in
[ADR-019](ADR-019-operators-accept-media-types.md).

- **Who declares support.** The pack that introduces a format need not
  add it to its own Operators. Each Operator declares the types it can
  handle. The astro pack could add TIFF to its solver without the image
  pack registering a solver or the astro pack implementing a TIFF reader.
- **Who selects a reader.** When an Operator requests decoded samples,
  the host selects the reader using the recorded media type. Operators
  retain authorized access to original bytes through the Asset context.
  An external solver may need the original file. Measuring file size
  requires no pixel reader.

The Registry still checks explicit media-type lists at registration.
Core still matches Operators to originals only. Having a reader grants
no permissions, schedules no work and makes no Operator eligible by itself.

### Where new work belongs

| Change | Responsibility |
|---|---|
| Support another file layout | Add a reader that interprets the format’s headers, sample encoding and missing values. A new layout alone does not warrant a pack. |
| Perform a new action | Add an Operator to the pack that owns the domain rules. List only the media types the action supports. |
| Introduce a distinct domain | Add a pack when related plugins and facts need a common owner. Reuse existing facet schemas for shared facts such as image width. |
| Share a reader | The host binds the recorded media type to a reader and supplies only the data authorized for this run. Packs never import one another, the server or core. |

A Source alone can recognize a new format. Offering decoded samples
also requires the host to bind a compiled-in reader to that media type.
Reject duplicate bindings in a build test or at startup. A reader can
start in a built-in pack behind a host adapter. If it moves to a dedicated
crate, the host links the crate. Packs use only the public plugin contract
to reach shared readers. Core remains independent of codecs and astronomy.

Two Operators may accept TIFF for different purposes. Before a goal can
include two eligible producers for the same outcome, such as a preview,
the host must have a deterministic rule for choosing one. This decision
leaves that choice open. Until then, keep one eligible producer per
outcome in the goal.

### Example: one field, two uses

For a FITS file, the reader interprets signed samples, scaling and missing
values. For a TIFF, its reader interprets the channels and sample layout.
Both readers report sample type, channel layout, missing values, applied
scaling and orientation. Keep missing samples distinct from black pixels.
Preserve precision when scaling or supply the stored values and scaling
parameters separately. The astro pack interprets observation facts such
as filter and exposure time.

- **Analysis** uses the original sample precision before display conversion.
  The astro pack prepares the samples and uses one star detection and solving
  algorithm for both inputs.
- **Display** can stretch or quantize samples for a browser. Preview decoding
  and encoding stay in the helper process with a fixed memory budget.
  A failed read must fail the run
  and leave no published preview. A JPEG preview cannot substitute for the
  original samples in analysis.

The shared resource is the decoding code. Separate runs can read the same
version independently. No plugin gains a storage path, a cross-run pixel
cache or the ability to load a decoder into the helper.

### Cost and adoption

Analysis also decodes files supplied by users. A codec can allocate memory
before it checks the image dimensions. Before shipping an analysis consumer,
provide a memory bound and failure isolation equivalent to the preview
helper. Exhausting the decoder’s memory must not interrupt other server
work. Readers may supply rows or blocks without retaining a whole image.

The host must maintain adapters and check that each operation that needs
decoded samples has a compatible reader. A missing reader must fail that
operation explicitly. The host must never guess a different format or
silently substitute display pixels.

Keep existing Sources, Operator identifiers, grants and stored provenance
as readers move. Introduce a shared interface around a concrete consumer.
Expose only the capability that plugins need through the public contract.
Keep decoder selection, buffer management and worker exit codes internal.

A useful check is to run one solver on equivalent FITS and TIFF star fields,
including reversed rows. Compare sky positions and image corners within the
solver’s stated tolerance. A new encoding of the same samples should need
a host binding, reader tests and an eligibility decision, without a second solver.

## Alternatives Considered

### Link shared reader crates directly from packs

- **Pros** Rust packs can share a parser without changing the Asset context.
- **Cons** Packs would depend on an internal crate beyond the public plugin
  contract. Decoding would run wherever each pack runs. Scripts and
  external providers could not call the Rust library directly.
- **Why not** A library alone cannot enforce a common memory and failure
  boundary. The host can enforce it for every consumer of decoded samples.

### One pack per format

- **Pros** Each format can ship and evolve independently.
- **Cons** Several packs need the same domain algorithms.
- **Why not** Adding another way to store a star field should not require
  another implementation of plate solving or a dependency between packs.

### Keep readers exclusive to domain packs

- **Pros** A parser and its first consumer can evolve together.
- **Cons** Another domain must duplicate parsing or ask the owner to add
  operations outside its expertise.
- **Why not** A general image pack should not need astronomy rules for
  an astronomical TIFF.

### Put all readers in the image pack and require other packs to use it

- **Pros** One pack can offer a consistent decoding interface.
- **Cons** Every consumer depends on the image pack and its release cycle.
- **Why not** The host can supply the same interface while keeping packs
  independent and enforcing access for each run.

### One pack per action

- **Pros** Import, preview generation and plate solving can ship separately.
- **Cons** Each action still needs readers. Related actions also need a way
  to share domain rules such as how to interpret observation metadata.
- **Why not** Operators already separate actions. Grouping related Operators
  in a pack lets them share domain knowledge without extra public interfaces.

---
id: adrs-adr026
date: 2026-12-24
status: proposed
title: 'ADR-026: Packs Decode Previews Through a Plugin-Contract Trait, and the Helper Writes Every JPEG'
description: Architecture decision record (ADR) for how more than one pack makes previews in the bounded preview helper. The plugin contract holds the preview runner, the preview failures and a decoder trait that returns 8-bit gray or RGB rows; each pack decodes its own formats, and the helper in the server picks the decoder by media type and writes the one JPEG.
---

# ADR-026: Packs Decode Previews Through a Plugin-Contract Trait, and the Helper Writes Every JPEG

## Context

A preview is a browser-ready JPEG that an Operator makes from one Asset
version. Every preview decode runs in a short-lived helper process with a
bounded heap ([ADR-020](ADR-020-bound-preview-decoding-in-a-child-process.md)).
The first preview code lived in one pack, the image pack: the runner
trait that the server implements, the list of failures that the helper
reports as exit statuses, the decoders, the scaling to 8 bits and the
JPEG writer. The helper binary called that pack directly.

A second pack, the astronomy pack, must now make previews of FITS frames.
A pack may depend only on the public plugin contract (`plugin-abi`),
never on another pack, so the astronomy pack cannot use the image pack's
types. The plugin contract is public but may change until it is frozen.

## Decision

The plugin contract holds the shared preview types: the runner trait, the
failure list with its exit statuses and reasons, the side limit, and a
decoder trait. A decoder takes a positioned input and a memory budget and
returns an image that gives its width, height, gray or RGB, and one row
of 8-bit samples at a time. Each pack implements a decoder for each media
type it previews and keeps its own decoding and scaling. The helper, in
the server, picks the decoder by media type from the compiled-in packs
and writes every JPEG with one writer.

## Consequences

- A new format, or a new pack, adds a decoder only. The JPEG settings,
  the encoder dependency and the row streaming live in one place.
- A decoder decodes the whole image into memory within the budget, and
  the writer then reads its rows from memory. A row read cannot fail. An
  image over the memory limit cannot stream from the stored file through
  this contract. To do that later, the decoder and image traits must
  change: the image must keep its input and report a failed row read,
  and the JPEG writer must handle that failure.
- Stretching and colour work for later formats build on the same rows:
  a pack changes what its rows hold, not how a JPEG is written.
- The plugin contract grows by three traits, two enums, a constant and
  a function, and third-party authors may come to depend on them. The
  decoder reads its input through the contract's existing candidate
  trait. A change to them is a
  public contract change.
- Each pack's preview Operator must accept exactly the media types its
  decoders handle, and no media type may have two decoders. Neither
  crate can see the other, so a test in the server checks both.
- Only packs compiled into the server reach the helper, because the
  helper links them and there is no dynamic Rust interface for plugins.
  A script or external-provider plugin cannot add a decoder, and would
  need another way to make a preview.
- The image pack's preview code splits across three crates, so one
  preview's path is harder to read in one file.

## Alternatives Considered

### Alternative 1: Each pack exports a whole preview job

- **Pros**: The smallest move. The plugin contract gains the runner, the
  failure list and a job signature, and each pack's job decodes and
  writes the JPEG as the image pack's does today.
- **Cons**: The astronomy pack needs the JPEG encoder and its own copy of
  the JPEG writer. Every later pack does too.
- **Why not**: The writer, its settings and the encoder dependency would
  be copied into each pack, and the copies can drift. Stretching and
  colour for frames would each touch a pack's own writer.

### Alternative 2: No plugin-contract change

- **Pros**: The public contract stays as it is. The astronomy pack
  declares its own runner trait and failure list, and the server
  implements both.
- **Cons**: Two runner traits and two exit-status lists must stay equal,
  and only a server test can check that. The JPEG writer is still
  copied.
- **Why not**: It keeps two copies of a contract that is the same in
  both packs. The helper and the runner must handle each pack's list
  separately, and a third pack would add a third.

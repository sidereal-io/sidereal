---
id: adrs-adr023
date: 2026-12-18
status: accepted
title: 'ADR-023: A File Goes to the First Source That Accepts It'
description: Architecture decision record (ADR) for how the host chooses a Source for an incoming file. The Registry offers the file to every registered Source in registration order; a refusal passes it on, and the first Source that proposes an Asset decides it.
---

# ADR-023: A File Goes to the First Source That Accepts It

## Context

A Source is the plugin that brings a file into the library: it looks at the
file's bytes, recognises its format and proposes an Asset with a media type.
Until now the server ran one Source by its id, the image pack's manual-upload
Source, so a file in any format that pack does not read was refused, even
when another pack had a Source for it. A second pack, the astro pack, now
recognises FITS files, and more packs will add more formats. The host needs
one rule for which Source gets a file, and that rule is part of the public
plugin contract: third-party Sources will rely on it, and every caller that
brings files in, such as an upload or a later watched folder, must follow the
same rule.

[ADR-019](ADR-019-operators-accept-media-types.md) settled the matching rule
for Operators: each declares the media types it accepts, and core runs it
only on those. This record settles the rule for Sources, which run before any
media type is known.

## Decision

The Registry offers each incoming file to every registered Source, one at a
time, in the order the Sources registered. A Source that refuses the file,
or says it cannot run yet, passes it on to the next. The first Source that
proposes an Asset decides it, and no later Source runs. A Source that fails,
rather than refusing, stops the whole attempt. When every Source refuses,
the refusal names every format the Sources declare, because no single
Source's own reason covers them all.

## Consequences

- No caller names a Source. The upload route, and any later route that
  brings files in, asks the Registry once and gets the same answer.
- A pack adds a format by registering a Source; no host code changes.
- Registration order matters. Where two Sources could both accept a file,
  the one registered first wins, so the host must register packs in a
  deliberate order, and a test should pin it.
- Each Source must declare the names of the formats it recognises, so the
  Registry can word a refusal that lists them all. A Source's own refusal
  reason no longer reaches the person uploading; it goes to the server log.
- A Source cannot yet say "this is my format, but I cannot take this file".
  Such a file is refused with the general list of formats. Adding that
  distinction needs a new kind of refusal that stops the search and keeps
  that Source's reason.
- Every refusing Source reads the file's first bytes. A Source that is slow
  to refuse delays every upload of a format registered after it.

## Alternatives Considered

### Alternative 1: The caller names the Source

- **Pros**: no change to the contract; the caller knows exactly which code
  runs.
- **Cons**: the caller must know every pack's formats before it reads the
  file, which is the Sources' job; each new caller repeats the choice.
- **Why not**: the server would need to recognise formats itself to pick a
  Source, which moves domain knowledge out of the packs that own it.

### Alternative 2: Each Source answers a cheap "do you recognise this?" first

- **Pros**: the host could find every Source that claims a file and report a
  conflict between two of them.
- **Cons**: two calls per Source for every file; a Source could claim a file
  and then refuse it in its run, which needs its own rule anyway.
- **Why not**: no two Sources claim the same file today, and a claim that can
  still fail gives nothing that the run's own refusal does not.

### Alternative 3: Choose a Source by the file name's extension or the client's media type

- **Pros**: no bytes are read to choose; familiar from web servers.
- **Cons**: the name and the client's type are often wrong or missing, and a
  file named `.png` that holds FITS bytes would reach the wrong Source.
- **Why not**: Sidereal decides a file's format from its bytes alone, never
  from its name or the client's type.

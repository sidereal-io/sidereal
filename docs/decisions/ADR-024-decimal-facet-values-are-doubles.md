---
id: adrs-adr024
date: 2026-12-19
status: accepted
title: 'ADR-024: Decimal Facet Values Are Doubles Stored as JSON Numbers'
description: Architecture decision record (ADR) for how a decimal facet value is represented. A plugin proposes it as a 64-bit floating-point number (a double), core stores it as a JSON number in the facet value's JSONB column, and the API returns it as a JSON number.
---

# ADR-024: Decimal Facet Values Are Doubles Stored as JSON Numbers

## Context

A facet is a typed, named fact about an Asset or an Asset version. Plugins
propose facet values through the public plugin contract, and core checks
and stores them. Each stored value is one row whose value sits in a JSONB
column, and the schema row names the value's type as text that core
checks ([ADR-017](ADR-017-facet-value-rows.md)). The first value type was a
count: a whole number from 0 to 2^53 − 1.

Many facts are not whole numbers. An astronomical frame's header holds an
exposure time of `0.5` seconds or a sensor temperature of
`-9.899999618530273` °C. Capture software writes these from 64-bit
floating-point numbers (IEEE 754 doubles), and the FITS file format writes
them as decimal text. JSON numbers and JavaScript numbers are doubles too.

The way a decimal is represented shows up in three places that are hard to
change together later: the type a plugin proposes, the JSON stored in every
row, and the JSON the API returns to clients.

## Decision

A decimal facet value is a double from end to end. A plugin proposes it as
an `f64`. Core accepts only a finite double, stores it as a JSON number,
and reads it back to the same double. The API returns it as a JSON number,
beside the facet's type, `decimal`.

## Consequences

- No layer converts a decimal: the plugin's double is the stored JSON
  number and the browser's `number`. A client formats it as it likes.
- A JSONB range query on a decimal facet, such as "exposure longer than
  300 seconds", works on the stored number directly once an expression
  index exists for that facet.
- A double holds about 15 to 17 significant digits and cannot hold every
  decimal exactly: `0.1` is stored as the nearest double. Printing the
  shortest text that reads back as the same double still shows `0.1`.
  A fact that needs more digits, or exact decimal arithmetic, needs a
  different type.
- Core must parse stored JSON numbers with correct rounding, so a value
  reads back as the exact double that was written. With `serde_json`,
  this needs its `float_roundtrip` feature.
- A decimal value cannot be compared for exact equality in the general
  case (not-a-number is not equal to itself), so the contract's value
  types implement only partial equality.
- Not-a-number and infinity have no JSON form, so core refuses them before
  it stores anything.

## Alternatives Considered

### Alternative 1: Exact decimal text, such as `"-9.899999618530273"`
- **Pros**: keeps every digit the source wrote; exact decimal arithmetic is
  possible.
- **Cons**: every client must parse the text; a JSONB range query needs a
  cast on every row; the API would return a string for a number.
- **Why not**: no source of these facts holds more precision than a
  double, because the software that writes them works in doubles. The
  parsing and casting cost would buy nothing.

### Alternative 2: A scaled whole number, such as milliseconds or millikelvin
- **Pros**: fits the existing whole-number storage and comparison exactly.
- **Cons**: each facet needs its own scale, written somewhere a client can
  find it; a value finer than the scale is lost.
- **Why not**: facts such as a camera's gain have no natural scale, and a
  short exposure such as `0.00005` seconds would need a scale chosen in
  advance for every facet.

### Alternative 3: A decimal library type in the plugin contract
- **Pros**: exact decimal values in Rust, with arithmetic.
- **Cons**: puts a third-party library type into the public plugin
  contract, which every plugin then depends on; still needs a conversion
  to JSON and to JavaScript, both of which use doubles.
- **Why not**: it ties the contract to one library's types and versions,
  for precision that no source of these facts carries.

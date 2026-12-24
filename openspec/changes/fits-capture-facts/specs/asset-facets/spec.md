## RENAMED Requirements

- FROM: `### Requirement: A facet has one of two value types`
- TO: `### Requirement: A facet has one of four value types`

## MODIFIED Requirements

### Requirement: Core checks every proposal before it stores any

Core SHALL refuse a proposed value whose facet has no registered schema, or
whose value does not fit the schema's value type, as "A facet has one of
four value types" says. When core refuses any proposal from a run, it SHALL
record the run as failed and SHALL store none of that run's proposals.

#### Scenario: An unknown facet
- **WHEN** an Operator that lists `test.missing` proposes a value for it, and no pack declares a schema named `test.missing`
- **THEN** the run is recorded as failed with a reason that names `test.missing`
- **AND** core stores no facet value from that run

#### Scenario: A value that does not fit its type
- **WHEN** an Operator proposes the value -1 for a count facet
- **THEN** the run is recorded as failed with a reason that names the facet
- **AND** core stores no facet value from that run

#### Scenario: A count above the largest count
- **WHEN** an Operator proposes the value 9007199254740992 for a count facet
- **THEN** the run is recorded as failed with a reason that names the facet
- **AND** core stores no facet value from that run

#### Scenario: The largest count
- **WHEN** an Operator proposes the value 9007199254740991 for a count facet
- **THEN** core stores the value 9007199254740991

#### Scenario: One refused proposal among valid ones
- **WHEN** an Operator proposes a valid value for `test.size` and then a value for a facet it did not declare
- **THEN** the run is recorded as failed
- **AND** core stores neither value

### Requirement: A facet has one of four value types

Each facet schema SHALL name one of four value types: count, decimal, text
or timestamp. Core SHALL accept a proposed value only when it fits that
type. A count SHALL accept a whole number from 0 to 9,007,199,254,740,991,
the largest whole number a JavaScript client reads exactly. A decimal
SHALL accept a finite number. A text SHALL accept a text value within its
bound. A timestamp SHALL accept any timestamp value. No type SHALL accept
another type's kind of value.

#### Scenario: A decimal value
- **WHEN** an Operator proposes the decimal value -9.899999618530273 for a decimal facet, and the run succeeds
- **THEN** core stores that value, and reading the version's facets gives exactly -9.899999618530273

#### Scenario: A decimal that is not finite
- **WHEN** an Operator proposes, in turn, the decimal values not-a-number, infinity and minus infinity for a decimal facet
- **THEN** each run is recorded as failed with a reason that names the facet
- **AND** core stores no facet value from those runs

#### Scenario: A text value
- **WHEN** an Operator proposes the text value `M 31 — "Andromeda" <b>` for a text facet, and the run succeeds
- **THEN** reading the version's facets gives exactly the text `M 31 — "Andromeda" <b>` with the type text

#### Scenario: A timestamp value
- **WHEN** an Operator proposes the timestamp 2026-12-19 21:04:33.120 UTC for a timestamp facet, and the run succeeds
- **THEN** reading the version's facets gives exactly the timestamp 2026-12-19 21:04:33.120 UTC with the type timestamp

#### Scenario: A value of the other type
- **WHEN** Operators propose, in turn, the whole-number value 300 for a decimal facet, the decimal value 300.0 for a count facet, the text value `300` for a decimal facet, the text value `2026-12-19T21:04:33Z` for a timestamp facet, and a timestamp value for a text facet
- **THEN** each run is recorded as failed with a reason that names its facet
- **AND** core stores no facet value from any of those runs

## ADDED Requirements

### Requirement: Core accepts a text value only within its bound

Core SHALL accept a text value, from any Operator, only when it holds
from 1 to 256 characters, counted as Unicode scalar values, and no control
character: none from U+0000 to U+001F and none from U+007F to U+009F. For
any other text value, core SHALL record the run as failed with a reason
that names the facet and does not hold the value, and SHALL store no facet
value from that run.

#### Scenario: The longest text
- **WHEN** an Operator proposes, for a text facet, a text value of 256 `é` characters, which is 512 bytes in UTF-8
- **THEN** the run succeeds, and reading the version's facets gives exactly those 256 characters

#### Scenario: Text that is too long
- **WHEN** an Operator proposes, for a text facet, a text value of 257 `x` characters
- **THEN** the run is recorded as failed with a reason that names the facet and does not hold the 257 characters
- **AND** core stores no facet value from that run

#### Scenario: Empty text
- **WHEN** an Operator proposes, for a text facet, the empty text value
- **THEN** the run is recorded as failed with a reason that names the facet
- **AND** core stores no facet value from that run

#### Scenario: Text with a control character
- **WHEN** Operators propose, in turn, for a text facet, the text values `Ha` followed by U+0000, `H` U+0009 `a`, `Ha` followed by U+000A, `Ha` followed by U+007F, and `Ha` followed by U+009B
- **THEN** each run is recorded as failed with a reason that names the facet
- **AND** core stores no facet value from those runs

### Requirement: Core keeps a text value as proposed

Core SHALL NOT shorten, trim or otherwise change a text value that it
accepts.

#### Scenario: Text is stored as proposed
- **WHEN** an Operator proposes the text value ` Ha ` for a text facet, with one space at each end
- **THEN** the run succeeds, and reading the version's facets gives exactly ` Ha `, with both spaces

### Requirement: A timestamp value is a UTC instant to the millisecond

A timestamp value SHALL be one instant in UTC, to the millisecond, from
0001-01-01 00:00:00.000 UTC to 9999-12-31 23:59:59.999 UTC, with no leap
second. The plugin contract SHALL give an Operator a timestamp only for a
date and time that exists in the Gregorian calendar within that range,
and SHALL give no timestamp for any other.

#### Scenario: The first and last instants
- **WHEN** Operators propose, in turn, the timestamps 0001-01-01 00:00:00.000 UTC and 9999-12-31 23:59:59.999 UTC for a timestamp facet
- **THEN** each run succeeds, and reading each version's facets gives exactly the timestamp proposed

#### Scenario: A leap day
- **WHEN** an Operator asks the plugin contract for the timestamp of 2024-02-29 00:00:00.000 UTC
- **THEN** the contract gives that timestamp

#### Scenario: Dates and times that do not exist
- **WHEN** an Operator asks the plugin contract, in turn, for the timestamps of 2026-02-30 21:04:33, 2100-02-29 00:00:00, 2026-13-01 00:00:00, 2026-12-19 24:00:00, 2026-12-19 21:60:00, 2026-12-19 23:59:60, 0000-12-31 23:59:59 and 10000-01-01 00:00:00, each with 0 milliseconds, and for 2026-12-19 21:04:33 with 1,000 milliseconds
- **THEN** the contract gives no timestamp for any of them

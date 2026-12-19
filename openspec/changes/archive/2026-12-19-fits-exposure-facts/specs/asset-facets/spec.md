## MODIFIED Requirements

### Requirement: Core checks every proposal before it stores any

Core SHALL refuse a proposed value whose facet has no registered schema, or
whose value does not fit the schema's value type, as "A facet has one of
two value types" says. When core refuses any proposal from a run, it SHALL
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

## ADDED Requirements

### Requirement: A facet has one of two value types

Each facet schema SHALL name one of two value types, and core SHALL accept
a proposed value only when it fits that type. A count SHALL accept a
whole-number value from 0 to 9,007,199,254,740,991, the largest whole
number a JavaScript client reads exactly. A decimal SHALL accept a decimal
value that is a finite number: whole or not, and positive, zero or
negative. Neither type SHALL accept the other type's kind of value.

#### Scenario: A decimal value
- **WHEN** an Operator proposes the decimal value -9.899999618530273 for a decimal facet, and the run succeeds
- **THEN** core stores that value, and reading the version's facets gives exactly -9.899999618530273

#### Scenario: A decimal that is not finite
- **WHEN** an Operator proposes, in turn, the decimal values not-a-number, infinity and minus infinity for a decimal facet
- **THEN** each run is recorded as failed with a reason that names the facet
- **AND** core stores no facet value from those runs

#### Scenario: A value of the other type
- **WHEN** an Operator proposes the whole-number value 300 for a decimal facet, and another Operator proposes the decimal value 300.0 for a count facet
- **THEN** each run is recorded as failed with a reason that names its facet
- **AND** core stores no facet value from either run

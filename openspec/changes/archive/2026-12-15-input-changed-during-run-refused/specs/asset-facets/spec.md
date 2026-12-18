## MODIFIED Requirements

### Requirement: The Operator reads only the bytes its version recorded

Core SHALL check the stored object's size against its Asset version before
running the Operator. After every return, including failure or cancellation,
core SHALL reopen the object and verify its size and BLAKE3 hash against
that version before storing facet values or publishing a preview. If either
check fails, core SHALL fail the run with the check's reason, overriding
any other error, and store no facet values or previews.

#### Scenario: The stored object changed on disk
- **WHEN** the stored object of a version of 1,234,567 bytes is cut to 1,000 bytes outside Sidereal, and core runs an Operator over that version
- **THEN** the run is recorded as failed with the reason `the stored object no longer matches its version`
- **AND** the Operator did not run, and core stores no facet value from that run

#### Scenario: The Operator overwrites its input and keeps the size
- **WHEN** an Operator over a version of 1,000 bytes overwrites the first byte of the stored object with a different byte, and then proposes a valid facet value
- **THEN** the run is recorded as failed with the reason `the stored object no longer matches its version`
- **AND** core stores no facet value from that run

#### Scenario: The Operator makes its input longer
- **WHEN** an Operator over a version of 1,000 bytes appends 10 bytes to the stored object, and then proposes a valid facet value and a valid preview
- **THEN** the run is recorded as failed with the reason `the stored object no longer matches its version`
- **AND** core stores no facet value and publishes no preview from that run

#### Scenario: A failed Operator changed its input
- **WHEN** an Operator overwrites a byte of the stored object, and then returns the failure `could not read the header`
- **THEN** the run is recorded as failed with the reason `the stored object no longer matches its version`, not `could not read the header`

#### Scenario: The stored object is gone after the run
- **WHEN** an Operator deletes the stored object of its version, and then proposes a valid facet value and a preview
- **THEN** the run is recorded as failed with a reason that starts with `the stored object could not be opened: `
- **AND** core stores no facet value and publishes no preview from that run

#### Scenario: The Operator leaves its input unchanged
- **WHEN** an Operator reads the whole stored object of its version without changing it, and proposes a valid facet value
- **THEN** the run is recorded as succeeded
- **AND** core stores that facet value

#### Scenario: The Operator changes its input and returns cancellation
- **WHEN** an Operator changes a byte in the stored object and returns cancellation
- **THEN** core records the run as failed with the reason `the stored object no longer matches its version`
- **AND** core stores no facet value and publishes no preview

#### Scenario: The Operator panics
- **WHEN** an Operator panics without returning
- **THEN** core skips the second check and records the run as failed with the reason `the operator stopped`
- **AND** core stores no facet value and publishes no preview

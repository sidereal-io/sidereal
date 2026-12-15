## MODIFIED Requirements

### Requirement: The Operator reads only the bytes its version recorded

Before it runs an Operator, core SHALL check that the stored object's size
is the size its Asset version recorded. When the sizes differ, core SHALL
record the run as failed with the reason `the stored object no longer
matches its version`, and SHALL NOT run the Operator.

After the Operator returns, whether it succeeded, failed or was cancelled,
core SHALL open the stored object again and check that its size and its
BLAKE3 hash are the size and hash its Asset version recorded. Core SHALL
make this check before it publishes a preview or stores a facet value from
the run. When the size or the hash differs, core SHALL record the run as
failed with the reason `the stored object no longer matches its version`,
in place of any other reason the run would have recorded, and SHALL store
no facet value and publish no preview from that run. When core cannot open
the stored object again, it SHALL record the run as failed with the reason
`the stored object could not be opened: <error>`, and SHALL store no facet
value and publish no preview from that run.

When the Operator stops without returning, core SHALL NOT make the check
after the run, and SHALL record the run as failed with the reason `the
operator stopped`.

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
- **WHEN** an Operator deletes the stored object of its version, and then proposes a valid facet value
- **THEN** the run is recorded as failed with a reason that starts with `the stored object could not be opened: `
- **AND** core stores no facet value from that run

#### Scenario: The Operator leaves its input unchanged
- **WHEN** an Operator reads the whole stored object of its version without changing it, and proposes a valid facet value
- **THEN** the run is recorded as succeeded
- **AND** core stores that facet value

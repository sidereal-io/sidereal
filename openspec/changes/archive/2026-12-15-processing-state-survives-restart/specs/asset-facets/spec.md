## MODIFIED Requirements

### Requirement: Every run is recorded as an operation run

Core SHALL record one operation run for each time it runs an Operator. The
record SHALL hold its own opaque id, the Operator's id and version, the Asset
version it read, the processing goal it served, the user who started it,
when it started and ended, and how it ended: `succeeded` or `failed`. A run
that ends with no proposals and no failure SHALL be `succeeded`. A run that
served a goal no user asked for SHALL record no user. A run recorded before
goals existed SHALL record no goal.

#### Scenario: A successful run
- **WHEN** an administrator's action makes core run an Operator that proposes one valid value
- **THEN** one operation run exists with outcome `succeeded`, the Operator's id and version, the version it read, that administrator as the user who started it, and an end time no earlier than its start time

#### Scenario: A run for an uploaded image's goal
- **WHEN** Nova uploads `nebula.png`, and the worker carries out its goal
- **THEN** each of its version's runs names that goal and Nova as the user who started it

#### Scenario: A run for a goal no user asked for
- **WHEN** the server gives a goal to `m31.png`, saved before goals existed, and the worker carries it out
- **THEN** each new run of its version names that goal and records no user who started it

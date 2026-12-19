# processing-goals Specification

## Purpose

Make the processing of each original's version durable and visible: one
processing goal records what must become true, a worker carries it out apart
from the upload, and a restart never loses the work.

## Requirements

### Requirement: Each original's version has one processing goal

Each version of an original SHALL have exactly one processing goal, named
`processed`. The goal SHALL cover the file-size, header and preview runs over
that version, run by those of its Operators that accept the version's media
type. A derived Asset's version, such as a preview, SHALL have no
goal. The goal's state SHALL be one of `pending`, `running`, `blocked`,
`satisfied` and `needs_attention`, with the meanings that the shared
glossary gives under "Goal state".

#### Scenario: A new upload's goal
- **WHEN** Nova uploads `nebula.png` and the server answers 201
- **THEN** the version of `nebula.png` has one goal, `processed`, and its preview's version has none

### Requirement: The upload records the goal with the Asset

A first upload SHALL record the new version's goal as `pending`, with the
uploading administrator as the user who asked for it, in the same
transaction that commits the Asset and its version. When that transaction
does not commit, the goal SHALL NOT exist. A repeat upload, answered 409,
SHALL record no goal and change no existing goal.

#### Scenario: The goal commits with the Asset
- **WHEN** Nova uploads `nebula.png` and the server answers 201
- **THEN** the 201 body's `asset.processing` is `pending`, and the goal names Nova as the user who asked for it

#### Scenario: The Asset's transaction fails
- **WHEN** Nova uploads `nebula.png` and PostgreSQL refuses the transaction that would commit the Asset
- **THEN** the answer is 503, and no Asset, version or goal exists

#### Scenario: A repeat upload changes no goal
- **WHEN** Nova uploads `cmyk.tif`, its goal ends `needs_attention`, and Nova uploads the same bytes again
- **THEN** the second answer is 409, its goal stays `needs_attention`, and no new run is recorded for its version

### Requirement: A worker carries out each goal apart from the upload

A worker in the server SHALL take `pending` goals from a queue that
PostgreSQL holds and carry out each one apart from the upload that recorded
it. It MAY take a goal before the upload's answer reaches the client. While
it carries out a goal, the goal SHALL be `running`. The worker SHALL run the
goal's Operators over its version in the goal's order, each started by the
user who asked for the goal. A client that goes away SHALL NOT stop a goal.

#### Scenario: A goal is carried out
- **WHEN** Nova uploads `nebula.png`, a PNG of 4,096 by 2,160 pixels, and its goal is carried out
- **THEN** the goal is `satisfied`, and its version has one succeeded file-size run, one succeeded header run and one succeeded preview run, each started by Nova
- **AND** reading the Asset returns its file size, `image.width` 4096, `image.height` 2160 and a `preview_url`

#### Scenario: A goal waits while another runs
- **WHEN** Nova uploads `m42.tif` while the worker is carrying out the goal of `nebula.png`
- **THEN** the upload of `m42.tif` answers 201 with `asset.processing` `pending`, and its goal is carried out after the goal of `nebula.png`

#### Scenario: A frame's goal is carried out
- **WHEN** Nova uploads the sample frame `m42.fits`, and its goal is carried out
- **THEN** the goal is `satisfied`, and its version has one succeeded run of the astro pack's file-size Operator and one succeeded run of `astro.read-header`, in that order, each started by Nova, and no other run

### Requirement: A goal is satisfied when every run it needs succeeded

The worker SHALL set a goal to `satisfied` when each of its runs succeeded or
was reused, and no run failed. An Operator that does not accept the goal's
version SHALL count as done: core records no run for it, and it SHALL NOT
stop the goal from being satisfied.

#### Scenario: An Operator that does not accept the version
- **WHEN** a host's goal names a test Operator that accepts only `image/jpeg`, and the worker carries out the goal of a PNG version whose other runs succeed
- **THEN** no run of the test Operator exists for that version, and the goal is `satisfied`

### Requirement: A failed run makes the goal need attention

When any run of a goal fails, the worker SHALL still run the goal's other
Operators, and SHALL then set the goal to `needs_attention`. The goal SHALL
keep the reason of each run that failed in that attempt, in run order, as
its messages. A goal in any other state SHALL have no messages.

#### Scenario: The preview run fails
- **WHEN** Nova uploads `cmyk.tif`, a TIFF whose first image is CMYK, 800 by 600 pixels, and its goal is carried out
- **THEN** the goal is `needs_attention`, with the one message `the TIFF image type is not supported`
- **AND** its file-size and header runs succeeded, and reading the Asset returns `image.width` 800 and `image.height` 600

#### Scenario: Two runs fail
- **WHEN** the worker carries out the goal of a file of 1,000 bytes that starts with the JPEG signature but has no readable frame header
- **THEN** the goal is `needs_attention`, with the messages `the JPEG header could not be read` and `the JPEG image could not be decoded`, in that order

### Requirement: A goal's messages hold no path or driver error

A goal's message SHALL be the run's reason. Core SHALL write no file path
or database driver's error into a reason: when it cannot open the version's
stored object, the reason SHALL be `the stored object could not be opened`,
and the server log SHALL name the cause. A reason an Operator gives, and a
facet name or Operator id that core quotes, SHALL appear as given. The
image pack's reasons SHALL be fixed words with no path.

#### Scenario: The stored object cannot be opened
- **WHEN** the worker carries out the goal of `nebula.png` while the server cannot open its stored object
- **THEN** the goal is `needs_attention`, with the message `the stored object could not be opened` for each of its runs, and no message holds the storage path
- **AND** the server log names the cause

### Requirement: A goal the server cannot run is blocked

A goal SHALL be `blocked` when the server cannot run it for a reason outside
the image:

- with no managed storage, at start every goal that is not `satisfied`
  SHALL become `blocked`, with no run recorded;
- when the goal names an Operator that the Registry lacks, the worker SHALL
  run the other Operators, and set the goal `blocked` if none failed.

A blocked goal SHALL have no messages, and the server log SHALL name the
cause. At the next start where the cause is gone, the goal SHALL run again.

#### Scenario: A start with no managed storage
- **WHEN** the server starts with no `storage.root`, and the database holds the `pending` goal of `nebula.png`
- **THEN** the goal is `blocked`, and no run is recorded for its version
- **AND** after the server starts again with the storage paired to that database, the goal ends `satisfied`

#### Scenario: An Operator that is not registered
- **WHEN** a host's goal names the Operator `test.missing`, which the Registry does not hold, and the worker carries out the goal of `nebula.png`
- **THEN** the goal is `blocked`, with no messages, and its file-size, header and preview runs are recorded

### Requirement: A start runs again every goal that is not satisfied

At each start with managed storage, before it answers requests, the server
SHALL set every goal that is `running`, `blocked` or `needs_attention` to
`pending`, so the worker carries it out again. A `satisfied` goal SHALL stay
as it is, and its runs SHALL NOT be repeated. Each run that a stopped server left `running` SHALL be
recorded `failed` with the reason `the server stopped before the run ended`.

#### Scenario: The server stopped during a run
- **WHEN** the server stops while the preview run of `m42.tif` is running, and then starts again
- **THEN** that preview run is `failed` with the reason `the server stopped before the run ended`
- **AND** the goal of `m42.tif` is carried out again and ends `satisfied`, with one new succeeded preview run

#### Scenario: A goal that needs attention runs again
- **WHEN** the goal of `cmyk.tif` is `needs_attention`, and the server starts again
- **THEN** a new preview run of its version is recorded, and the goal ends `needs_attention` with the message `the TIFF image type is not supported`

#### Scenario: A satisfied goal stays
- **WHEN** the goal of `nebula.png` is `satisfied`, and the server starts again
- **THEN** no new run is recorded for its version, and the goal stays `satisfied`

### Requirement: A re-run reuses each run that already succeeded

When the worker carries out a goal, it SHALL NOT run an Operator again over
the goal's version when a run of the same Operator id and Operator version
over that version has already succeeded. That run's facet values and preview
SHALL stand. A run of another version of the Operator SHALL NOT count.

#### Scenario: Only the failed run runs again
- **WHEN** the goal of `nebula.png` needs attention because a test preview Operator failed once, and the server starts again with that Operator now succeeding
- **THEN** its version has one file-size run and one header run, two preview runs, the second `succeeded`, and the goal is `satisfied`

#### Scenario: A new Operator version runs again
- **WHEN** the file-size run of `nebula.png` succeeded under the file-size Operator's version `1`, and the goal runs again with that Operator registered at version `2`
- **THEN** a new file-size run under version `2` is recorded for its version

### Requirement: A goal whose run cannot be recorded waits for the next start

When core cannot record a run or its outcome, the worker SHALL log the line
that "The server log names each failed upload run" gives, and SHALL still
run the goal's other Operators, logging that line for each run it cannot
record. It SHALL then leave the goal `running` and go on to the next goal.
The next start SHALL run the goal again.

#### Scenario: PostgreSQL refuses the runs' records
- **WHEN** PostgreSQL refuses the runs' records while the worker carries out the goal of `nebula.png`
- **THEN** the goal stays `running`, and the server goes on answering requests
- **AND** after the next start with PostgreSQL available, the goal ends `satisfied`

### Requirement: Each original saved before goals existed gets one

At start, the server SHALL give each version of an original that has no
goal a `pending` goal, with no user who asked for it. Its runs SHALL record
no user. The worker SHALL then carry it out as any other goal, reusing every
run that already succeeded.

#### Scenario: An image saved before this change
- **WHEN** the server starts with this change over a database that holds `nebula.png`, whose file-size run succeeded and which has no header run and no preview
- **THEN** its version gets a goal, and the goal ends `satisfied`
- **AND** its version has its one earlier file-size run, unchanged, and one new header run and one new preview run, each with no user who started it
- **AND** reading the Asset returns its width, height and a `preview_url`

### Requirement: The worker announces each state it sets

Each time the worker takes a goal and sets it `running`, and each time the goal's task returns, whatever state it returns, the server SHALL send the Asset message of that goal's Asset, as the asset-library capability describes. A goal task that ends without returning, because it panicked or the server stopped it, SHALL send no second message. The goal changes made by a start SHALL send no message.

#### Scenario: Running, then done
- **WHEN** Sam has the socket open, a host's goal names first a test Operator that does not end until the test releases it, the worker is busy with the goal of `m31.jpg`, Nova uploads `nebula.png`, the socket receives the upload's Asset message for `nebula.png` with `processing` `pending`, and the test then releases the Operator for `m31.jpg` only
- **THEN** before the test releases the Operator for `nebula.png`, the socket receives an Asset message for `nebula.png` with `processing` `running`
- **AND** after the release, it receives a message for `nebula.png` with `processing` `satisfied`, and every message for it after that one also has `processing` `satisfied`

#### Scenario: A goal that needs attention
- **WHEN** Sam has the socket open, and Nova uploads `cmyk.tif`, whose preview run fails
- **THEN** the last Asset message the socket receives for `cmyk.tif` has `processing` `needs_attention` and `preview_url` `null`

#### Scenario: The preview arrives with the final state
- **WHEN** Sam has the socket open, and Nova uploads `m42.tif`, whose preview run succeeds
- **THEN** the last Asset message the socket receives for `m42.tif` has `processing` `satisfied` and `preview_url` `/api/assets/<id>/preview`

#### Scenario: The final state cannot be recorded
- **WHEN** Sam has the socket open, PostgreSQL refuses every update of a goal to a state other than `running`, and Nova uploads `m42.tif`, whose preview run succeeds
- **THEN** the last Asset message the socket receives for `m42.tif` has `processing` `running` and `preview_url` `/api/assets/<id>/preview`

#### Scenario: A start sends nothing
- **WHEN** the server starts with no `storage.root` over a database that holds the `pending` goal of `nebula.png`, and Sam then opens the socket and waits 70 seconds
- **THEN** the goal is `blocked`, and every text message the socket receives is `{"type":"heartbeat"}`

### Requirement: The processed goal names its Operators in order

The `processed` goal SHALL name these Operators, in this order:
`image.measure-file-size`, `astro.measure-file-size`, `image.read-header`,
`astro.read-header` and `image.make-preview`. The astro pack's file-size
Operator SHALL come after the image pack's and before the image pack's
header Operator. The astro pack's header Operator SHALL come after the image
pack's header Operator and before the preview Operator.

#### Scenario: The goal's Operator list
- **WHEN** the production server builds its `processed` goal
- **THEN** the goal names exactly `image.measure-file-size`, `astro.measure-file-size`, `image.read-header`, `astro.read-header` and `image.make-preview`, in that order

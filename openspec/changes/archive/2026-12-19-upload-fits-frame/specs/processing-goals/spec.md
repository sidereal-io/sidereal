## MODIFIED Requirements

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
- **THEN** the goal is `satisfied`, and its version has one succeeded run of the astro pack's file-size Operator, started by Nova, and no other run

## ADDED Requirements

### Requirement: The processed goal names its Operators in order

The `processed` goal SHALL name these Operators, in this order:
`image.measure-file-size`, `astro.measure-file-size`, `image.read-header`
and `image.make-preview`. The astro pack's file-size Operator SHALL come
after the image pack's and before the header Operator.

#### Scenario: The goal's Operator list
- **WHEN** the production server builds its `processed` goal
- **THEN** the goal names exactly `image.measure-file-size`, `astro.measure-file-size`, `image.read-header` and `image.make-preview`, in that order

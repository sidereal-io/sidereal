## MODIFIED Requirements

### Requirement: Reading an Asset returns its facets without provenance

The `facets` array SHALL hold one entry for each facet value of the Asset
and of its current version, ordered by facet name. Each entry SHALL hold
`name`, `label`, `type`, `value` and `unit`, with the label, type and unit
taken from the schema version the value was written under. An Asset with
no facet values SHALL have an empty `facets` array. The response SHALL NOT
include provenance.

#### Scenario: An Asset with its file size
- **WHEN** a signed-in administrator reads the Asset of `nebula.png`, uploaded before this change, with 1,234,567 bytes, whose file-size run succeeded
- **THEN** the response is 200 and its `asset.facets` is `[{"name":"image.file-size","label":"File size","type":"count","value":1234567,"unit":"bytes"}]`

#### Scenario: An Asset with its file size and dimensions
- **WHEN** a signed-in administrator reads the Asset of `nebula.png`, uploaded after this change, a PNG of 1,234,567 bytes and 4,096 by 2,160 pixels, whose file-size and header runs succeeded
- **THEN** the response is 200 and its `asset.facets` is `[{"name":"image.file-size","label":"File size","type":"count","value":1234567,"unit":"bytes"},{"name":"image.height","label":"Height","type":"count","value":2160,"unit":"pixels"},{"name":"image.width","label":"Width","type":"count","value":4096,"unit":"pixels"}]`

#### Scenario: An Asset whose header run failed
- **WHEN** a signed-in administrator reads the Asset of a PNG of 1,000 bytes, uploaded after this change, whose file-size run succeeded and whose header run failed
- **THEN** the response is 200 and its `asset.facets` is `[{"name":"image.file-size","label":"File size","type":"count","value":1000,"unit":"bytes"}]`

#### Scenario: An Asset with no facets
- **WHEN** a signed-in administrator reads an Asset that has no facet values
- **THEN** the response is 200 and its `asset.facets` is `[]`

## ADDED Requirements

### Requirement: A facet entry names its value type

The `type` of each entry in an Asset's `facets` array SHALL be `count` or
`decimal`. A count's `value` SHALL be a JSON whole number. A decimal's
`value` SHALL be a JSON number that reads back as the value core stored.

#### Scenario: An Asset with a decimal facet
- **WHEN** a signed-in administrator reads the Asset of a frame whose `astro.fits.sensor-temperature` value is -9.899999618530273
- **THEN** the response is 200 and its `asset.facets` holds `{"name":"astro.fits.sensor-temperature","label":"Sensor temperature","type":"decimal","value":-9.899999618530273,"unit":"°C"}`

#### Scenario: A decimal with no fraction
- **WHEN** a signed-in administrator reads the Asset of a frame whose `astro.fits.exposure-time` value is 300
- **THEN** its entry for `astro.fits.exposure-time` has the `type` `decimal` and a `value` that a JSON reader reads as the number 300

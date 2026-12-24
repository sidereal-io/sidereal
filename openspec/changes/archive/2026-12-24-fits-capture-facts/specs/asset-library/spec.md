## MODIFIED Requirements

### Requirement: A facet entry names its value type

The `type` of each entry in an Asset's `facets` array SHALL be `count`,
`decimal`, `text` or `timestamp`. A count's `value` SHALL be a JSON whole
number. A decimal's `value` SHALL be a JSON number that reads back as the
value core stored. A text's `value` SHALL be a JSON string that holds
exactly the text core stored. A timestamp's `value` SHALL be a JSON string
of the form `YYYY-MM-DDThh:mm:ss.sssZ`: RFC 3339 text in UTC, with exactly
three digits of fraction and a `Z` at the end.

#### Scenario: An Asset with a decimal facet
- **WHEN** a signed-in administrator reads the Asset of a frame whose `astro.fits.sensor-temperature` value is -9.899999618530273
- **THEN** the response is 200 and its `asset.facets` holds `{"name":"astro.fits.sensor-temperature","label":"Sensor temperature","type":"decimal","value":-9.899999618530273,"unit":"°C"}`

#### Scenario: A decimal with no fraction
- **WHEN** a signed-in administrator reads the Asset of a frame whose `astro.fits.exposure-time` value is 300
- **THEN** its entry for `astro.fits.exposure-time` has the `type` `decimal` and a `value` that a JSON reader reads as the number 300

#### Scenario: An Asset with a text facet
- **WHEN** a signed-in administrator reads the Asset of a frame whose `astro.fits.filter` value is `Ha`
- **THEN** the response is 200 and its `asset.facets` holds `{"name":"astro.fits.filter","label":"Filter","type":"text","value":"Ha","unit":""}`

#### Scenario: Text with quotes and markup
- **WHEN** a signed-in administrator reads the Asset of a frame whose `astro.fits.object` value is `O'Brien "M 31" <b>`
- **THEN** its entry for `astro.fits.object` has the `type` `text` and a `value` that a JSON reader reads as exactly `O'Brien "M 31" <b>`

#### Scenario: An Asset with a timestamp facet
- **WHEN** a signed-in administrator reads the Asset of a frame whose `astro.fits.capture-time` value is 2026-12-19 21:04:33.120 UTC
- **THEN** the response is 200 and its `asset.facets` holds `{"name":"astro.fits.capture-time","label":"Capture time","type":"timestamp","value":"2026-12-19T21:04:33.120Z","unit":""}`

#### Scenario: A timestamp on a whole second and in an early year
- **WHEN** a signed-in administrator reads Assets whose `astro.fits.capture-time` values are, in turn, 2026-12-19 21:04:33.000 UTC and 0001-01-01 00:00:00.000 UTC
- **THEN** their `astro.fits.capture-time` values are, in turn, `"2026-12-19T21:04:33.000Z"` and `"0001-01-01T00:00:00.000Z"`

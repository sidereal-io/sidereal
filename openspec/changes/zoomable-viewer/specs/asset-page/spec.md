<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## MODIFIED Requirements

### Requirement: The asset page shows the image, its name and its facts

While its image is collapsed, the asset page SHALL show the image whole, its
name as literal text, and then its facts: the `Format` line, then one line
for each facet the server returns, in the server's order. Each facet line
SHALL show the facet's label, then its value with digits grouped in threes
by commas, then its unit. A line with an empty unit SHALL show no unit.
Every value and unit SHALL be in the mono face. The page SHALL show no
provenance. While the image is expanded, the `image-viewer` capability says
what shows.

#### Scenario: A new upload's page
- **WHEN** Nova opens the asset page of `nebula.png`, uploaded after this change, a PNG of 1,234,567 bytes and 4,096 by 2,160 pixels
- **THEN** the page shows the image, the name `nebula.png`, and these lines in this order: `Format` with `PNG`, `File size` with `1,234,567 bytes`, `Height` with `2,160 pixels`, and `Width` with `4,096 pixels`
- **AND** each value and unit is in the mono face, and the `Format` line shows no unit

#### Scenario: An image with only its file size
- **WHEN** Nova opens the asset page of a PNG uploaded after Sidereal began recording file sizes but before this change, whose `image.file-size` is 1234567
- **THEN** the page shows its image, its name, the line `Format` with `PNG` and then only the line `File size` with `1,234,567 bytes`

#### Scenario: An image uploaded before Sidereal recorded any facts
- **WHEN** Nova opens the asset page of a JPEG that has no facet values
- **THEN** the page shows its image, its name and only the line `Format` with `JPEG`

#### Scenario: A name or label holds markup
- **WHEN** an Asset's name or a facet's label includes HTML markup
- **THEN** the page shows it as literal text and runs no markup

#### Scenario: The page after collapsing
- **GIVEN** Nova expanded the image of `nebula.png`
- **WHEN** Nova collapses it
- **THEN** the page shows the image whole, the name `nebula.png` and its facts, as before it expanded

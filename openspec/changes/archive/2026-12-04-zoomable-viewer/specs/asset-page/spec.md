<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## MODIFIED Requirements

### Requirement: The asset page shows the image, its name and its facts

While its image is collapsed, the asset page SHALL show the image whole, its
name as literal text, and then its facts: the `Format` line, then one line
for each facet the server returns, in the server's order. Each facet line
SHALL show the facet's label, then its value with digits grouped in threes
by commas, then its unit. A line with an empty unit SHALL show no unit.
Every value and unit SHALL be in the mono face. The page SHALL show no
provenance.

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

### Requirement: The asset page follows DESIGN.md

The asset page SHALL follow the asset page section of DESIGN.md and use only
its tokens. Its image SHALL have square corners and SHALL NOT be cropped.
While the image is expanded and zoomed in, parts of it lie outside the
window; they are only out of view, not cut off, and panning brings them
into view.

#### Scenario: The page uses tokens
- **WHEN** the web unit tests read the asset page's stylesheet
- **THEN** every color, size, spacing and font value it uses is a token that DESIGN.md defines

### Requirement: The asset page shows no processing failure

When a processing run for the Asset failed, the asset page SHALL show the
`Format` line and the facts the server returns while its image is
collapsed, and SHALL show no message about that run. While the image is
expanded, the facts are hidden, as `image-viewer` says, and show again on
collapse. When the image's bytes cannot be displayed, the image area SHALL
still show `This image could not be displayed.`, as for any image.

#### Scenario: The header run failed
- **WHEN** Nova opens the asset page of a PNG uploaded after this change whose file-size run succeeded with 1,000 bytes and whose header run failed
- **THEN** the page shows its name, the line `Format` with `PNG`, and then only the line `File size` with `1,000 bytes`
- **AND** the page shows no message about the failed run

#### Scenario: Every run failed
- **WHEN** Nova opens the asset page of a PNG whose file-size run and header run both failed, so the server returns no facets
- **THEN** the page shows its image, its name and only the line `Format` with `PNG`

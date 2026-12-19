## MODIFIED Requirements

### Requirement: The asset page shows the image's format

The first fact line of every asset page SHALL be `Format`, from the Asset's
media type, with no unit. The media type `image/png` SHALL show as `PNG`,
`image/jpeg` as `JPEG`, `image/tiff` as `TIFF`, `image/fits` as `FITS`, and
any other media type as literal text, exactly as the server returns it.

#### Scenario: A JPEG's page
- **WHEN** Nova opens the asset page of an Asset whose media type is `image/jpeg`
- **THEN** the page's first fact line is `Format` with `JPEG`

#### Scenario: A TIFF's format
- **WHEN** Nova opens the asset page of an Asset whose media type is `image/tiff`
- **THEN** the page's first fact line is `Format` with `TIFF`

#### Scenario: A frame's format
- **WHEN** Nova opens the asset page of an Asset whose media type is `image/fits`
- **THEN** the page's first fact line is `Format` with `FITS`

#### Scenario: A media type the page does not know
- **WHEN** Nova opens the asset page of an Asset whose media type is `image/x-test`
- **THEN** the page's first fact line is `Format` with `image/x-test`

#### Scenario: A media type holds markup
- **WHEN** an Asset's media type includes HTML markup
- **THEN** the `Format` line shows it as literal text and runs no markup

### Requirement: The asset page shows the image through its preview

The asset page SHALL show the image from the Asset's `preview_url`. When the
`preview_url` is `null`, it SHALL show the image from the `original_url`,
apart from a frame, as "A frame with no preview says so on the page"
says. When the browser cannot show that image, "An image that
cannot display keeps its name on the page" applies. An answer whose
`preview_url` is neither `null` nor `/api/assets/<id>/preview` for the
page's own Asset SHALL count as not a valid Asset.

#### Scenario: A TIFF's page
- **WHEN** Nova opens the asset page of `m42.tif`, an 8-bit RGB TIFF of 800 by 600 pixels whose goal is `satisfied`
- **THEN** the page shows the image from `/api/assets/<id>/preview`, the name `m42.tif`, and these lines in this order: `Format` with `TIFF`, `File size` with its bytes, `Height` with `600 pixels`, and `Width` with `800 pixels`

#### Scenario: An image saved before this change
- **WHEN** Nova opens the asset page of `nebula.png`, saved before this change, whose goal is `pending` and whose `preview_url` is `null`
- **THEN** the page shows the image from `/api/assets/<id>/original`

#### Scenario: A TIFF with no preview still loads its original
- **WHEN** Nova opens the asset page of `m42.tif`, whose media type is `image/tiff` and whose `preview_url` is `null`
- **THEN** the page shows the image from `/api/assets/<id>/original`, not `No preview yet.`

#### Scenario: A TIFF whose preview run failed
- **WHEN** Nova opens the asset page of `cmyk.tif`, whose preview run failed, and the browser cannot show its original
- **THEN** the page shows its name, the line `Format` with `TIFF` and its other facts beside `This image could not be displayed.`
- **AND** the page shows `Needs attention` and the message `the TIFF image type is not supported`

#### Scenario: A preview address from elsewhere
- **WHEN** the server answers the asset page's request with a `preview_url` of `https://example.com/x.jpg`
- **THEN** the page shows `The image could not be loaded.` and a Retry button

## ADDED Requirements

### Requirement: A frame with no preview says so on the page

When the Asset's `preview_url` is `null` and its media type is `image/fits`,
the asset page SHALL show the text `No preview yet.` in the image's place,
in the frame that "An image that cannot display keeps its name on the page"
uses. It SHALL NOT request the original, and SHALL offer no `Expand`
control. The name and the facts SHALL show as for any other Asset.

#### Scenario: A frame's page
- **WHEN** Nova opens the asset page of `m42.fits`, the sample frame of 5,760 bytes, whose goal is `satisfied` and whose `preview_url` is `null`
- **THEN** the page shows `No preview yet.` in the image's place, the name `m42.fits`, the lines `Format` with `FITS` and `File size` with `5,760 bytes`, in that order, and the line `Processing` with `Done`
- **AND** the page makes no request to `/api/assets/<id>/original` and shows no `Expand` control

#### Scenario: A frame that has a preview
- **WHEN** Nova opens the asset page of an Asset whose media type is `image/fits` and whose `preview_url` is `/api/assets/<id>/preview`
- **THEN** the page shows the image from `/api/assets/<id>/preview`, not `No preview yet.`

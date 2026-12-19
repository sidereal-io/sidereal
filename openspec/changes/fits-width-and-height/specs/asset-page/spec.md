## MODIFIED Requirements

### Requirement: A frame with no preview says so on the page

When the Asset's `preview_url` is `null` and its media type is `image/fits`,
the asset page SHALL show the text `No preview yet.` in the image's place,
in the box that "An image that cannot display keeps its name on the page"
uses. It SHALL NOT request the original, and SHALL offer no `Expand`
control. The name and the facts SHALL show as for any other Asset.

#### Scenario: A frame's page
- **WHEN** Nova opens the asset page of `m42.fits`, the sample frame of 5,760 bytes and 8 by 8 pixels, whose goal is `satisfied` and whose `preview_url` is `null`
- **THEN** the page shows `No preview yet.` in the image's place, the name `m42.fits`, the lines `Format` with `FITS`, `File size` with `5,760 bytes`, `Height` with `8 pixels` and `Width` with `8 pixels`, in that order, and the line `Processing` with `Done`
- **AND** the page makes no request to `/api/assets/<id>/original` and shows no `Expand` control

#### Scenario: A frame that has a preview
- **WHEN** Nova opens the asset page of an Asset whose media type is `image/fits` and whose `preview_url` is `/api/assets/<id>/preview`
- **THEN** the page shows the image from `/api/assets/<id>/preview`, not `No preview yet.`

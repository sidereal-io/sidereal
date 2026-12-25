<!-- A preview is a derived Asset that holds a browser-ready image of one version. A frame is one FITS image file. See openspec/glossary.md. -->

## MODIFIED Requirements

### Requirement: A list entry carries its current version's media type

The `media_type` of a list entry, an upload answer and an Asset message
SHALL be the media type of the Asset's current version, as its Source
recognised it from the bytes.

#### Scenario: A frame in the list
- **WHEN** Nova lists the library after uploading the sample frame as `m42.fits`, whose goal is `satisfied`
- **THEN** the entry for `m42.fits` has the `media_type` `image/fits`, `preview_url` `/api/assets/<id>/preview` and `processing` `satisfied`

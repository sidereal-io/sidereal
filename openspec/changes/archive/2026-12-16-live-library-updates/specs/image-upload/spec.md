<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## MODIFIED Requirements

### Requirement: The signed-in library uploads the files Nova picks

The Library SHALL show one `Upload` button that opens the file picker
for one or more files of any type. Choosing files SHALL start their
upload at once, as "The chosen files go one at a time" says. Each committed
image SHALL show with its name, as text, and its image. Each saved file SHALL refresh
the library without a page reload. Health, username and sign-out SHALL
stay as they are, the events socket SHALL behave as instance-access says,
and the view SHALL follow DESIGN.md.

#### Scenario: First upload appears
- **WHEN** Nova presses Upload, chooses `nebula.png`, and the server accepts it
- **THEN** the library shows `nebula.png` and its image without reloading

#### Scenario: Several new images appear
- **WHEN** Nova picks `nebula.png` and `m31.jpg` in one pick, and the server accepts both
- **THEN** the library shows both images by name without reloading

#### Scenario: The picker offers any file
- **WHEN** Nova presses Upload
- **THEN** the file picker limits the files it offers to no type

#### Scenario: Upload in progress
- **WHEN** an upload request is pending and the Library shows
- **THEN** the Library shows the chosen filename as uploading, and neither a second press nor a second choice sends another request

#### Scenario: Library after restart
- **WHEN** Nova opens the signed-in view after the server restarts with the same database and storage
- **THEN** the library loads and displays the saved image by name

#### Scenario: Filename contains markup
- **WHEN** the library contains an image whose display name includes HTML markup
- **THEN** the name appears as literal text and executes no markup

### Requirement: The Library shows each image's processing state

The Library SHALL show, under each image's name, the word for its
`processing` state: `Pending`, `Running`, `Blocked`, `Done` for `satisfied`,
or `Needs attention` for `needs_attention`. It SHALL show the state that the
latest of these gave for the image: the list's last load, or the last Asset
message the Library applied for it. A list entry whose `processing` is not
one of the five states SHALL make the list not valid, so the Library shows
its library error and Retry control.

#### Scenario: A new upload shows Pending
- **WHEN** Nova uploads `nebula.png`, the server answers 201, the list that the answer causes gives it `processing` `pending`, and no Asset message for `nebula.png` arrives before that list loads
- **THEN** the Library shows `Pending` under the name `nebula.png`

#### Scenario: The state as of the last load
- **WHEN** the Library lists `nebula.png` as `pending`, the socket is closed, and its goal then becomes `satisfied` with no new list request
- **THEN** the Library still shows `Pending` under `nebula.png`
- **AND** after the list loads again, it shows `Done`

#### Scenario: A message changes the state
- **WHEN** the Library lists `nebula.png` as `pending`, and an Asset message for `nebula.png` then arrives with `processing` `satisfied`, with no new list request
- **THEN** the Library shows `Done` under `nebula.png`

#### Scenario: Each state's word
- **WHEN** the list gives five images the states `pending`, `running`, `blocked`, `satisfied` and `needs_attention`
- **THEN** the Library shows `Pending`, `Running`, `Blocked`, `Done` and `Needs attention` under their names

#### Scenario: A state the Library does not know
- **WHEN** the list gives an image the `processing` value `finished`
- **THEN** the Library shows its library error and Retry control

## ADDED Requirements

### Requirement: The Library applies each Asset message

While the Library shows a loaded list and no list request is pending, each
Asset message with a valid entry SHALL change the list at once, with no list
request. A list answer counts as shown once the Library has parsed its body,
even before the screen updates. The message SHALL replace the image with the
entry's `id` in place, with the entry's name, image and state, or else add the
entry at the end. The next list load SHALL show the order that `GET /api/assets` gives.

#### Scenario: A new image appears
- **WHEN** the Library lists `nebula.png`, and an Asset message arrives for a new Asset named `m31.jpg`
- **THEN** the Library shows `nebula.png` and then `m31.jpg`, and starts no list request

#### Scenario: A message just after the list answers
- **WHEN** the list request answers with `nebula.png` as `running`, and an Asset message for `nebula.png` with `processing` `satisfied` arrives before the Library has shown that answer
- **THEN** the Library shows `Done` under `nebula.png`

#### Scenario: A reload can reorder two uploads that ran at the same time
- **WHEN** the Library lists `nebula.png`, Asset messages then add `m31.jpg` and `m42.tif` in that order, and the list then loads giving `nebula.png`, `m42.tif` and `m31.jpg`
- **THEN** the Library shows `nebula.png`, `m42.tif` and `m31.jpg`, in that order

#### Scenario: A preview appears
- **WHEN** the Library lists `m42.tif` with `preview_url` `null` and `processing` `running`, and an Asset message for it arrives with `preview_url` `/api/assets/<id>/preview` and `processing` `satisfied`
- **THEN** the Library shows `m42.tif` from `/api/assets/<id>/preview`, with `Done` under its name, in the same place in the list

#### Scenario: The asset page does not change
- **WHEN** Nova shows the asset page of `nebula.png` with `Pending`, and an Asset message for it arrives with `processing` `satisfied`
- **THEN** the asset page still shows `Pending`

### Requirement: A message never takes an image backwards

This rule SHALL override the other Asset message rules, for a message
applied at once or kept during a load. For a message with the image's
`current_version_id`, the Library SHALL ignore it when its `processing`
state comes before the image's (`pending`, `running`, then any final
state), and otherwise SHALL keep the image's `preview_url` when the
message's is `null`. A message for another version SHALL replace the image
whole.

#### Scenario: An older message does not hide a preview
- **WHEN** a list request is pending, an Asset message arrives for `m42.tif` with `processing` `running` and `preview_url` `null`, and the list then loads with `m42.tif` as `running` with `preview_url` `/api/assets/<id>/preview` and the same `current_version_id`
- **THEN** the Library shows `m42.tif` from `/api/assets/<id>/preview`, with `Running` under its name

#### Scenario: A message for another version replaces the image
- **WHEN** the Library lists `m42.tif` as `satisfied` with `preview_url` `/api/assets/<id>/preview`, and an Asset message arrives for it with another `current_version_id`, `processing` `pending` and `preview_url` `null`
- **THEN** the Library shows `m42.tif` from `/api/assets/<id>/original`, with `Pending` under its name

#### Scenario: An older message does not take the state back
- **WHEN** a list request is pending, an Asset message arrives for `nebula.png` with `processing` `pending`, the list then loads with `nebula.png` as `running` with the same `current_version_id`, and no further message arrives
- **THEN** the Library shows `Running` under `nebula.png`

### Requirement: The Library keeps or ignores the messages it cannot apply

An Asset message that arrives while a list request is pending SHALL be kept,
whatever the Library shows meanwhile, and applied over that list, in arrival
order, once it has loaded. While the Library shows its library error and no
list request is pending, it SHALL ignore Asset messages. It SHALL ignore a
message that is not JSON, whose `type` is not `asset`, or whose `asset` is not
a valid list entry, and SHALL keep its list as it was.

#### Scenario: A message during a load
- **WHEN** a list request is pending, an Asset message arrives for `nebula.png` with `processing` `satisfied`, and the list then loads with `nebula.png` as `running`
- **THEN** the Library shows `Done` under `nebula.png`

#### Scenario: A message during the reload after an upload
- **WHEN** the Library lists `nebula.png` as `running`, an upload is saved, so the Library requests the list again while it still shows `nebula.png`, an Asset message then arrives for `nebula.png` with `processing` `satisfied` and a `preview_url`, and the list request then answers with `nebula.png` as `running` and `preview_url` `null`
- **THEN** the Library shows `Done` under `nebula.png`, and shows `nebula.png` from that `preview_url`

#### Scenario: A message the Library does not use
- **WHEN** the Library lists `nebula.png` as `pending`, and messages arrive with the text `not json`, with `{"type":"other"}`, and with an Asset whose `processing` is `finished`
- **THEN** the Library still shows `nebula.png` with `Pending`, and shows no library error

#### Scenario: A message while the list shows its error
- **WHEN** the list request fails, so the Library shows its library error, and an Asset message arrives for `nebula.png`
- **THEN** the Library still shows its library error and Retry control, and no card

### Requirement: The Library loads the list again each time the socket opens

Each time the events socket opens, the first time included, the Library SHALL
load the list again, so it holds every change it could have missed while no
socket was open. A list load still pending when the socket opens SHALL give
way to the new one at once: its answer, whenever it lands, SHALL change
nothing the Library shows. While the socket is closed, the Library SHALL keep
showing its list, and SHALL show no message about the socket.

#### Scenario: The socket comes back
- **WHEN** the Library lists `nebula.png` as `running`, the socket closes with code 1006, the goal of `nebula.png` becomes `satisfied`, and the socket then opens again
- **THEN** the Library starts a list request, and once it answers, shows `Done` under `nebula.png`

#### Scenario: A late answer from the load the socket replaced
- **WHEN** the Library lists `nebula.png`, a list request is pending, the socket opens, and the old request then answers 503 before the new one answers with `nebula.png` as `satisfied`
- **THEN** the Library never shows its library error, and once the new request answers, it shows `Done` under `nebula.png`

#### Scenario: While the socket is down
- **WHEN** the Library lists `nebula.png`, and the socket closes with code 1006
- **THEN** the Library still shows `nebula.png` and its state, and shows no message about the socket

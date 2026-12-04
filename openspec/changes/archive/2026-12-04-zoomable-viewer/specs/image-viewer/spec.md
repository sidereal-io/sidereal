<!-- Plain language: Name the actor, condition and observable result. Explain necessary domain terms using the agreed glossary. Keep requirement and scenario headings and WHEN/THEN syntax exactly as required. -->

## Purpose

Let Nova expand the image on the asset page in place to fill the browser
window, then zoom and pan it at full resolution to check detail such as focus
and star shape; the expanded state, called the image viewer, has no address of
its own.

## ADDED Requirements

### Requirement: The asset page offers an Expand control

When the asset page's image has loaded and displays, the asset page SHALL
show a button named `Expand` with the image. While the image is still
loading, or when it cannot display, the page SHALL show no `Expand` button.
On the asset page, the image SHALL show whole at the page's size: the wheel,
a drag or a pinch over it SHALL NOT zoom or pan it.

#### Scenario: A loaded image offers Expand
- **WHEN** Nova opens the asset page of `nebula.png` and its image loads
- **THEN** the page shows a button named `Expand`

#### Scenario: An image that cannot display offers no Expand
- **WHEN** the asset page's image fails to load in the browser
- **THEN** the page shows `This image could not be displayed.` and no `Expand` button
- **AND** clicking that message changes nothing on the page

#### Scenario: The collapsed image does not zoom
- **WHEN** Nova turns the mouse wheel over the image on the asset page
- **THEN** the image keeps its size and position, and no zoom percentage shows

### Requirement: Expanding fills the window with the image

Pressing `Expand`, or clicking the image on the asset page, SHALL expand the
image in place to fill the browser window. While expanded, the top bar and
the asset page's name and facts SHALL be hidden. The address SHALL stay
`/assets/<id>`, and the document SHALL NOT reload. The image SHALL open at
fit, centred in the window.

#### Scenario: Nova expands with the button
- **WHEN** Nova presses `Expand` on the asset page of `nebula.png`, an image of 4,096 by 2,160 pixels, in a window of 1,440 by 900 CSS pixels with a device pixel ratio of 1
- **THEN** the image fills the window at fit: 1,440 CSS pixels wide and centred vertically
- **AND** the top bar, the name `nebula.png` and the facts are not visible
- **AND** the address is still `/assets/<id>` and the document was not reloaded

#### Scenario: Nova expands by clicking the image
- **WHEN** Nova clicks the image on the asset page
- **THEN** the image expands to fill the window, at fit

#### Scenario: A small image opens at 100%
- **WHEN** Nova expands an image of 800 by 600 pixels in a window of 1,440 by 900 CSS pixels with a device pixel ratio of 1
- **THEN** the zoom is 100%, the image is 800 by 600 CSS pixels, and it is centred in the window

### Requirement: Expanding does not fetch the image again

The image viewer SHALL show the image that the asset page has already
loaded. Expanding, zooming, panning and collapsing SHALL NOT send another
request for the image. The image routes' `Cache-Control: no-store` stays
as the asset-library spec sets it. From the press of `Expand` until the
image viewer has drawn the image, the image SHALL stay in view, with no
frame where the window shows no image.

#### Scenario: The server refuses the image after the page loaded it
- **GIVEN** the asset page of `nebula.png` has loaded its image, and every later request for that image would fail
- **WHEN** Nova expands the image, zooms to 400% and collapses it
- **THEN** the image showed throughout, and the browser sent no request for the image after the first

#### Scenario: The window is resized while the image viewer opens
- **GIVEN** a large image on the asset page
- **WHEN** Nova presses `Expand` and the window becomes narrower before the image viewer has drawn the image
- **THEN** on every frame, every device pixel where the image lies in the window shows the image, with no empty part, from the press until the image viewer has drawn the image at the new fit
- **AND** from the first frame after the resize, the image shows at the new fit, and nothing of it shows beyond its edges at that fit

### Requirement: Collapsing returns to the asset page

While the image is expanded, pressing `Collapse` or the Escape key SHALL
return the asset page to how it was before it expanded: top bar, image,
name and facts. Focus SHALL return to the `Expand` button. The next expand
SHALL open at fit again. The browser's Back action while expanded SHALL
leave the asset page, as it would from the collapsed page.

#### Scenario: Nova collapses with the button
- **GIVEN** Nova has expanded the image and zoomed to 400%
- **WHEN** Nova presses `Collapse`
- **THEN** the asset page shows the top bar, the image whole, its name and its facts
- **AND** keyboard focus is on the `Expand` button

#### Scenario: Nova collapses with Escape
- **WHEN** Nova presses Escape while the image is expanded
- **THEN** the asset page shows its top bar, name and facts again

#### Scenario: The next expand starts at fit
- **GIVEN** Nova zoomed to 400% and then collapsed
- **WHEN** Nova presses `Expand` again
- **THEN** the image shows at fit, centred

#### Scenario: Back leaves the asset page
- **GIVEN** Nova opened the asset page from the Library and expanded its image
- **WHEN** Nova uses the browser's Back action
- **THEN** the address is `/` and the Library shows

### Requirement: Zoom and pan are not kept

The expanded state, the zoom and the pan SHALL NOT be stored in the address
or anywhere else. Reloading the page SHALL show the asset page collapsed.

#### Scenario: Nova reloads while expanded
- **GIVEN** Nova has expanded the image and zoomed to 200%
- **WHEN** Nova reloads the page
- **THEN** the address is `/assets/<id>` and the asset page shows collapsed, with its top bar, image, name and facts

### Requirement: 100% is one image pixel per physical screen pixel

At 100%, one image pixel SHALL cover exactly one physical screen pixel,
whatever the display's scaling or the browser's zoom. At a zoom `z`, the
image's CSS size SHALL be its size in image pixels times `z`, divided by
the device pixel ratio, also after the ratio changes while expanded.
Where this spec says the image is centred, or an image point stays under
the pointer or at the centre, it holds to within one device pixel.

#### Scenario: A high-density display
- **WHEN** Nova expands an image 4,000 pixels wide in a window whose device pixel ratio is 2, and presses `1`
- **THEN** the zoom shows `100%` and the image is 2,000 CSS pixels wide

#### Scenario: Browser zoom at 150%
- **WHEN** the window's device pixel ratio is 1.5, and Nova expands an image 3,000 pixels wide and presses `1`
- **THEN** the zoom shows `100%` and the image is 2,000 CSS pixels wide

#### Scenario: The ratio changes while expanded
- **GIVEN** the device pixel ratio is 1.5 and the zoom is 100%
- **WHEN** the device pixel ratio changes to 1 while the image is expanded
- **THEN** the zoom still shows `100%`, and each device pixel over the image has the colour of exactly one image pixel

### Requirement: The zoom stays between fit and 800%

The zoom is the number of physical screen pixels that one image pixel
covers, as a percentage. Fit is the largest zoom, up to 100%, at which the
whole image is visible in the window. While expanded, the zoom SHALL NOT go
below fit or above 800%. A zoom
action that would pass either limit SHALL stop at that limit. Fit SHALL
never be above 100%, so an image smaller than the window is never enlarged
at fit.

#### Scenario: Zooming out stops at fit
- **WHEN** the image is at fit and Nova presses `-`
- **THEN** the zoom does not change

#### Scenario: Zooming in stops at 800%
- **WHEN** the zoom is 800% and Nova presses `+` or turns the wheel to zoom in
- **THEN** the zoom stays 800%

### Requirement: Panning keeps the image on screen

While expanded, Nova SHALL pan by dragging the image or with the arrow keys.
Along each axis where the zoomed image is larger than the window, panning
SHALL stop when the image's edge reaches the window's edge, so no empty
space shows on that axis. Along each axis where the zoomed image is not
larger than the window, the image SHALL stay centred and SHALL NOT pan.

#### Scenario: Nova drags the image
- **GIVEN** the device pixel ratio is 1, the zoom is 200%, and the image's right edge is at least 100 CSS pixels beyond the window's right edge
- **WHEN** Nova drags the image 100 CSS pixels to the left with the mouse
- **THEN** the image moves 100 CSS pixels to the left, to within one device pixel

#### Scenario: Panning stops at the edge
- **GIVEN** the zoom is 200% and the image's left edge is at the window's left edge
- **WHEN** Nova drags the image to the right, or presses the left arrow key
- **THEN** the image's left edge stays at the window's left edge

#### Scenario: A drag past the edge stops exactly at the edge
- **GIVEN** the device pixel ratio is 1, the zoom is 200%, and the image's left edge is 50 CSS pixels beyond the window's left edge
- **WHEN** Nova drags the image 200 CSS pixels to the right with the mouse
- **THEN** the image's left edge is at the window's left edge, to within one device pixel

#### Scenario: A cancelled drag stops panning
- **GIVEN** the zoom is 200% and Nova is dragging the image
- **WHEN** the browser cancels the drag, and the pointer then moves
- **THEN** the image stays where the drag left it

#### Scenario: An axis that fits stays centred
- **GIVEN** a wide image whose zoomed height is less than the window's height
- **WHEN** Nova drags the image upward
- **THEN** the image stays centred vertically

#### Scenario: The arrow keys pan
- **GIVEN** the zoom is 200% and the image's right edge is beyond the window's right edge
- **WHEN** Nova presses the right arrow key
- **THEN** the image moves to the left, showing more of its right side

### Requirement: The wheel and pinch zoom around the pointer

While expanded, turning the mouse wheel or a trackpad pinch over the image
SHALL zoom in or out around the pointer: the image point under the pointer
SHALL stay under the pointer, unless the pan limits move it. A two-finger
pinch on a touch screen SHALL zoom the same way around the point between
the fingers. The wheel SHALL NOT scroll the page while expanded.

#### Scenario: Nova zooms into a star
- **GIVEN** the zoom is 200%, the image is larger than the window on both axes, and the pointer is over a star away from the window's centre
- **WHEN** Nova turns the wheel to zoom in
- **THEN** the zoom percentage rises, and the same star is still under the pointer, to within one device pixel

#### Scenario: Nova zooms out with the wheel
- **GIVEN** the zoom is 400%
- **WHEN** Nova turns the wheel to zoom out
- **THEN** the zoom percentage falls, and stays at or above fit

#### Scenario: The wheel zooms out from an edge
- **GIVEN** the zoom is 400% and the image's left edge is at the window's left edge
- **WHEN** Nova turns the wheel to zoom out with the pointer over the right half of the window
- **THEN** on every frame drawn while the zoom changes, the image's left edge stays at the window's left edge, with no empty space beside it
- **AND** when the zoom stops, it is the zoom that the same wheel turn gives with the pointer at the window's centre

#### Scenario: Nova pinches on a touch screen
- **GIVEN** the zoom is 100% on a touch screen
- **WHEN** Nova spreads two fingers on the image
- **THEN** the zoom percentage rises, and the image point between the fingers stays between them, unless the pan limits moved it

#### Scenario: Nova pinches on a Safari trackpad
- **GIVEN** the browser is Safari, the zoom is 100%, and the pointer is over a star
- **WHEN** Nova spreads two fingers on the trackpad
- **THEN** the zoom percentage rises, the same star is still under the pointer, unless the pan limits moved it, and the page itself does not zoom, because the image viewer cancels each gesture event

### Requirement: Keys zoom, fit and show 100%

While expanded, these keys SHALL act on the image:

- `+` or `=` zooms in by a factor of √2, so two presses double the zoom.
- `-` zooms out by a factor of √2.
- `0` sets the zoom to fit, centred.
- `1` sets the zoom to 100%.
- The arrow keys pan.
- Escape collapses.

`+`, `-` and `1` SHALL zoom around the centre of the window, subject to the
pan limits. The keys SHALL do nothing to the image while it is collapsed.

#### Scenario: Plus doubles in two presses
- **GIVEN** the zoom is 100%
- **WHEN** Nova presses `+` twice
- **THEN** the zoom shows `200%`

#### Scenario: Zero fits
- **GIVEN** the zoom is 400%
- **WHEN** Nova presses `0`
- **THEN** the image shows at fit, centred

#### Scenario: One shows 100% around the centre
- **GIVEN** the image is at fit, and the image point at the window's centre is a given star
- **WHEN** Nova presses `1`
- **THEN** the zoom shows `100%` and that star is still at the window's centre, unless the pan limits moved it

#### Scenario: Keys do nothing while collapsed
- **WHEN** Nova presses `+` on the asset page with the image collapsed
- **THEN** the image keeps its size and position

### Requirement: Double-click switches between fit and 100%

While expanded, a double-click on the image SHALL set the zoom to 100% when
the zoom is fit, keeping the clicked image point under the pointer, subject
to the pan limits. At any other zoom, a double-click SHALL set the zoom to
fit, centred.

#### Scenario: From fit to 100%
- **GIVEN** a large image at fit
- **WHEN** Nova double-clicks a star on it
- **THEN** the zoom shows `100%` and the star is still under the pointer, unless the pan limits moved it

#### Scenario: Back to fit
- **GIVEN** the zoom is 250%
- **WHEN** Nova double-clicks the image
- **THEN** the image shows at fit, centred

### Requirement: Only Collapse, Fit and the zoom float over the image

While expanded, the image viewer SHALL show exactly these over the image: a
`Collapse` button, a `Fit` button, and the current zoom as a whole-number
percentage, such as `37%` or `100%`, in the mono face. Only the loading
indicator and the error with `Retry`, from the requirements on full
resolution, MAY show as well. It SHALL show no zoom-in, zoom-out or 100%
button. Pressing `Fit` SHALL set the zoom to fit,
centred. The percentage SHALL change as the zoom changes.

#### Scenario: The controls while expanded
- **WHEN** Nova expands an image
- **THEN** the image viewer shows the buttons `Collapse` and `Fit` and the zoom percentage, and no other button, while full resolution has loaded

#### Scenario: Fit after zooming
- **GIVEN** the zoom is 300%
- **WHEN** Nova presses `Fit`
- **THEN** the image shows at fit, centred, and the percentage shows the fit zoom

### Requirement: Pixels show as sharp squares above 100%

Once the full-resolution image covers the view, at 100% each device pixel
over the image SHALL show the colour of exactly one image pixel, with no
smoothing. Above 100%, each image pixel SHALL show as a block of
whole device pixels in its own colour, with no blending: `n` by `n` at a
whole multiple `n` of 100%, and blocks that MAY differ by one device pixel
between whole multiples, where the zoom SHALL NOT snap. This holds on every
such frame, at any window size.

#### Scenario: At 100%
- **WHEN** the device pixel ratio is 1.5 and the zoom is 100%
- **THEN** each device pixel over the image has the colour of the image pixel at that position, as the browser decoded the image

#### Scenario: Zoomed past 100%
- **WHEN** the device pixel ratio is 1.5 and the zoom is 400%
- **THEN** each image pixel shows as a block of 4 by 4 device pixels, each in that pixel's colour in the image as the browser decoded it

#### Scenario: Between whole multiples
- **GIVEN** the device pixel ratio is 1.5 and the zoom is 100%
- **WHEN** Nova presses `+` once, so the zoom shows `141%`
- **THEN** each device pixel over the image has the colour of the image pixel under that device pixel's centre, as the browser decoded the image, and no colour blended from two pixels

#### Scenario: A small image opens sharp at 100%
- **GIVEN** an image of 800 by 600 pixels in a window of 801 by 601 CSS pixels at a device pixel ratio of 1
- **WHEN** Nova presses `Expand`, and the image opens at fit, which is 100%
- **THEN** on every frame from the press on, each device pixel over the image has the colour of one image pixel as the browser decoded it, with no colour blended from two pixels

#### Scenario: A window of odd width
- **GIVEN** the window is 801 by 601 CSS pixels and the device pixel ratio is 1.5
- **WHEN** the zoom is 100%, and then 400%
- **THEN** at 100% each device pixel over the image has the colour of the image pixel at that position, and at 400% each image pixel shows as a block of 4 by 4 device pixels in its colour

#### Scenario: A wheel step across 100%
- **GIVEN** the zoom is below 100%
- **WHEN** Nova turns the wheel to zoom in past 100%
- **THEN** every frame drawn at 100% or above with full resolution loaded shows sharp pixels, and every frame drawn below 100% shows the image smoothed

### Requirement: Full resolution loads under an indicator

At 100% or above, until the full-resolution image covers the view, the
image viewer SHALL show the parts of the image it has ready, smoothed, and
a loading indicator. It SHALL NOT show larger pixels from a smaller copy of
the image, or a blank view. The indicator SHALL go once full resolution
covers the view.

#### Scenario: A zoom to 100% from far below it
- **GIVEN** an image of 4,800 by 3,600 pixels shows at fit, 25%, and has not been shown at 100% or above
- **WHEN** Nova presses `1`
- **THEN** every frame drawn at 100% either shows the image smoothed with the loading indicator, or, once full resolution covers the view, shows each device pixel over the image in the colour of the image pixel at that position, as the browser decoded it, with no loading indicator
- **AND** no frame shows larger pixels from a smaller copy of the image, or a blank view
- **AND** a frame with full resolution follows, and the loading indicator goes

### Requirement: Full resolution that does not load shows an error

If full resolution has not covered the view 5 seconds after it was first
needed at 100% or above, or the image at the detail that fit needs has not
covered the view 5 seconds after the press of `Expand`, the image viewer
SHALL show an error and a `Retry` button. It SHALL keep the
image in view, smoothed, and the keys, `Collapse` and `Fit` SHALL keep
working. `Retry` SHALL try again from the image the asset page already
loaded, with no new request for the image.

#### Scenario: Full resolution does not arrive
- **GIVEN** Nova pressed `1` and full resolution has not covered the view
- **WHEN** 5 seconds pass
- **THEN** the image viewer shows the error and a `Retry` button, with the image still in view
- **AND** pressing `Fit` still sets the zoom to fit

#### Scenario: Nova retries
- **GIVEN** the error and `Retry` show
- **WHEN** Nova presses `Retry` and full resolution then covers the view
- **THEN** the error and the loading indicator go, and the pixels are sharp

### Requirement: Below 100% the image is smoothed at high quality

Below 100%, the image SHALL be smoothed with high-quality resampling, so
that fine detail shows as its average colour, with no aliasing or moiré.
This holds on every frame drawn below 100%, including each frame of a
wheel or pinch zoom.

#### Scenario: At fit
- **WHEN** the device pixel ratio is 1.5 and a large image shows at fit, below 100%
- **THEN** some device pixels over the image have colours blended from neighbouring pixels of the image as the browser decoded it

#### Scenario: Fine detail at fit shows no moiré
- **GIVEN** an image of 4,800 by 3,600 pixels with a region of alternating black and white one-pixel stripes, in a window of 800 by 600 CSS pixels at a device pixel ratio of 1.5
- **WHEN** the image shows at fit, 25%
- **THEN** every device pixel over the striped region, away from its edges, is mid grey, within a tenth of the range from black to white

#### Scenario: Fine detail stays smooth after a resize
- **GIVEN** the same image shows at fit
- **WHEN** the window becomes narrower
- **THEN** at the new fit, every device pixel over the striped region, away from its edges, is still mid grey, within a tenth of the range from black to white

### Requirement: The window size sets fit

When the window changes size while expanded, fit SHALL be computed again for
the new size. An image at fit SHALL stay at fit, centred. At any other zoom,
the zoom SHALL stay the same, raised to the new fit if it is now below fit,
and the pan limits SHALL apply again.

#### Scenario: Resizing at fit
- **GIVEN** a large image shows at fit
- **WHEN** the window becomes narrower
- **THEN** the image still shows whole, at the new fit, centred

#### Scenario: Resizing at 400%
- **GIVEN** the zoom is 400% and the image is larger than the window on both axes
- **WHEN** the window becomes narrower
- **THEN** the zoom still shows `400%`, the image point at the window's centre is the same, unless the pan limits moved it, and the first frame drawn after the resize already shows this

### Requirement: Every image viewer action works from the keyboard

`Expand`, `Collapse` and `Fit` SHALL be buttons that a keyboard can reach
and press, and so SHALL `Retry` while it shows. On expand, keyboard focus
SHALL move into the image viewer, and while expanded Tab and Shift+Tab
SHALL reach only the image viewer's buttons, never the rest of the page or
the browser's own controls. The
keys in "Keys zoom, fit and show 100%" SHALL work while focus is anywhere in
the image viewer.

#### Scenario: Nova uses only the keyboard
- **GIVEN** the asset page of `nebula.png`, an image of 4,096 by 2,160 pixels, in a window of 1,440 by 900 CSS pixels with a device pixel ratio of 1
- **WHEN** Nova tabs to `Expand`, presses Enter, presses `+` once, so the image is larger than the window on both axes, presses the right arrow key, and then presses Escape
- **THEN** the image expanded, zoomed in, moved to the left, and collapsed, and focus is on `Expand`

#### Scenario: Tab stays in the image viewer
- **WHEN** Nova presses Tab, or Shift+Tab, three times while the image is expanded
- **THEN** after each press, focus is on `Collapse` or `Fit`

#### Scenario: Tab after clicking the image
- **GIVEN** the image is expanded and Nova has just clicked the image
- **WHEN** Nova presses Shift+Tab, or Tab
- **THEN** focus is on `Collapse` or `Fit`

### Requirement: The image viewer follows DESIGN.md

The image viewer SHALL follow the image viewer section of DESIGN.md and use
only tokens that DESIGN.md defines. The image SHALL have square corners and
SHALL NOT be cropped. At fit the whole image shows. Zoomed in, parts of the
image lie outside the window; they are only out of view, not cut off, and
panning brings them into view.

#### Scenario: The stylesheet uses tokens
- **WHEN** the web unit tests read the image viewer's stylesheet
- **THEN** every color, size, spacing and font value it uses is a token that DESIGN.md defines

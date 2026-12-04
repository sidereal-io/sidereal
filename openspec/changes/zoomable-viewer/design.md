<!-- Plain language: Help the next implementer find the approach, understand the choices and act on the plan. Explain necessary technical terms. Put each risk beside its mitigation and each open question beside the decision it affects. -->

## Context

- **The asset page** (`web/src/AssetPage.tsx`) shows one `<img>` from the
  Asset's `imageUrl`: the preview, or else the original. Its `Picture`
  component already tracks a broken image and shows
  `This image could not be displayed.` in its place. `SignedIn` renders
  `<AssetPage key={id}>`, so moving to another Asset, Back, or the end of
  the session unmounts the page and everything inside it.
- **The top bar** belongs to `App` (`web/src/App.tsx`). Screens fill its two
  slots through `InBar` portals (`web/src/Bar.tsx`). The asset page cannot
  hide the bar through its own markup.
- **The preview is full resolution** (`openspec/specs/image-preview`): an
  8-bit JPEG with the image's own width and height. The image viewer zooms
  that one file (D1). There is no tile pyramid.
- **Tests.** Unit tests run in Vitest with jsdom and Testing Library
  (`web/src/AssetPage.test.tsx`). jsdom has no layout, no
  `HTMLDialogElement.showModal()`, no `inert` and no canvas, so
  OpenSeadragon cannot run there. The browser
  journey (`web/e2e/upload.spec.ts`, run by `mise run e2e`) drives Chromium
  through Playwright against a real server, with the database fixture up
  (`mise run db-up`). It builds its images in the test, so it needs no
  committed fixture. Its TIFF is 120 by 80 pixels, too small to pan, so
  the journey adds a larger image.
- **The image routes send `Cache-Control: no-store`**
  (`server/crates/server/src/assets.rs`), a deliberate privacy rule of the
  `asset-library` spec. A second `<img>` with the same address may fetch
  the image again, and that request can fail. So the image is never
  fetched twice (D16).
- **Look.** DESIGN.md puts the asset viewer in the gallery family: images
  edge to edge, controls float over them. Floating control bars use
  `radius-8`. It has no image viewer section yet. The user chose HTML
  drafts, then Penpot, then DESIGN.md, before the build (D11).

## Goals / Non-Goals

**Goals:**

- One image viewer component, opened from the asset page, with no change to
  routing, the server or the API.
- OpenSeadragon draws the expanded image, with smoothing turned off from
  100% up, so pixels stay sharp at every zoom (D18). It draws from the
  `<img>` the asset page already loaded, and fetches nothing (D16).
- Zoom maths in plain functions with no React, DOM or OpenSeadragon, so the
  rules in the spec (fit capped at 100%, 800%, √2 steps, the meaning of
  100%, the readout) live in one place.
- Real-browser proof of the facts jsdom cannot show: the viewer covers the
  top bar, Tab stays inside it, the wheel and drag behave as the spec says,
  100% is one device pixel, and pixels are sharp above 100% and smoothed
  below it.

**Non-Goals:**

- The browser's own fullscreen mode (D3).
- A tile pyramid on the server, or any image other than the one the asset
  page shows (D1). The viewer cuts tiles in the browser from the loaded
  image (decision 2); the server serves the same one file.
- Rotation, flipping, comparing two images, or a histogram or screen
  stretch. OpenSeadragon's own keys for these are turned off.
- Keeping zoom or pan anywhere (D5).
- Touch layouts for phones beyond what pinch and drag give: DESIGN.md has
  mobile layouts as a non-goal.

## Test Seams

- **Primary test seam:** the asset page's component tests in
  `web/src/AssetPage.test.tsx` (Vitest, jsdom, Testing Library). jsdom has
  no canvas, so OpenSeadragon cannot run there. The tests mock the viewer's
  renderer module (`web/src/imageViewerRenderer.ts`, decision 2) with
  `vi.mock`, and assert what the asset page owns: `Expand`, expanding,
  collapsing, focus, Tab wrapping, the keys and buttons and the zoom each
  asks the renderer for, the readout, and no second request. The zoom
  maths has its own tests in `web/src/viewerGeometry.test.ts`.
- **Existing seams reused:** the browser journey in `web/e2e/upload.spec.ts`
  (or a sibling file in `web/e2e/` on the same stack). It runs the real
  renderer in Chromium, and proves what jsdom cannot: the viewer covers the
  top bar, Tab and Shift+Tab stay in it, Escape collapses, Back leaves the
  page, no second image request is sent, a real mouse drag and the wheel
  pan and zoom within the limits, and the pixels on screen match the
  decoded image. It uploads a generated PNG of about 1,600 by 1,200 pixels
  with a busy pattern, larger than its window on both axes. The token test
  in `AssetPage.test.tsx`, which checks that a stylesheet uses only
  DESIGN.md tokens, is reused for the viewer's stylesheet.

## Scrutiny Tier & Blast Radius

- **Tier:** medium. One subsystem, the web app's asset page. It adds one
  runtime dependency, OpenSeadragon, used only inside the image viewer. No
  contract, schema, API or authorization changes. The care goes into
  device pixels, smoothing, and keyboard and focus behaviour.
- **Blast radius:** `web/src/AssetPage.tsx` and `AssetPage.css`, a new image
  viewer component, renderer module, stylesheet and geometry module in
  `web/src/`, `web/package.json` and the lock file, `DESIGN.md`, possibly
  `web/src/styles/tokens.css`, and the e2e journey. The Library, the server
  and the database are untouched.

## Decisions

### 1. The image viewer is a modal `<dialog>` beside the asset page's image

The asset page keeps its one `<img>` as today. `Picture` also renders a
`<dialog>`, closed, holding the renderer's container and the `Collapse`,
`Fit` and zoom readout controls. Expanding calls `showModal()`; collapsing
calls `close()`. The `<img>` stays in the page, behind the open dialog, and
is never removed or given a new `src`. The renderer draws from it
(decision 2), so the viewer sends no second request (D16).

An open modal dialog goes in the browser's top layer, above everything,
including `App`'s top bar. The rest of the document becomes inert: it
cannot be clicked or focused. Open, the dialog is styled to fill the window
(`position: fixed`, full width and height, no margin, no border), so the
top bar, name and facts are hidden behind it (D3). `Expand` sits outside
the dialog. The renderer starts when the dialog opens and is destroyed when
it closes, so each expand opens at fit.

- **Escape.** The dialog's `cancel` event fires on Escape. The handler
  calls `preventDefault()` and collapses through the same path as the
  `Collapse` button. A `close` event handler also runs that path, because
  some browsers close a modal dialog on a repeated Escape without a
  cancelable `cancel` event. Either way the state ends collapsed and focus
  moves to `Expand`.
- **Focus.** On open, focus goes to `Collapse`, the first control. On
  collapse, the component focuses the `Expand` button by ref, also when
  Nova expanded by clicking the image (D14).
- **Tab.** A modal dialog makes the page inert, but Tab from its last
  control can still leave for the browser's own controls. The dialog's
  `keydown` handler therefore wraps focus: Tab on `Fit` moves to `Collapse`,
  and Shift+Tab on `Collapse` moves to `Fit`. Each calls `preventDefault()`.
  The zoom readout is text, not a tab stop, and OpenSeadragon's canvas is
  made unfocusable (`tabIndex = -1`), so Tab reaches only the two buttons.
- **Back.** Expanding pushes no history entry, so Back leaves the asset page
  as it would when collapsed.
- **Unmounting.** Back, moving to another Asset and the end of the session
  all unmount `AssetPage`, which removes the open dialog. An effect's
  cleanup destroys the renderer.

Alternatives:

- *The `<img>` itself inside the dialog,* shown in the page while closed.
  That was the plan before D18. With OpenSeadragon drawing the expanded
  image, the `<img>` no longer needs to move, and the closed dialog needs
  no special styling to show in the page.
- *A `position: fixed` layer plus `inert` on the rest.* The asset page does
  not own the top bar or `#root`, so it would need a context from `App` to
  mark them inert, and its own Escape and focus handling. The dialog gives
  all of this from the platform.
- *The Fullscreen API.* Out of scope (D3).

### 2. OpenSeadragon draws the expanded image from the loaded `<img>`

`web/src/imageViewerRenderer.ts` is the only module that imports
`openseadragon`. It exports `createRenderer(container, image, onChange)`,
which returns `{ zoomTo, zoomBy, panBy, fit, view, destroy }`, in the
units of decision 3. Everything below lives inside it, so the asset page
and its tests never see OpenSeadragon, and another renderer, such as our
own canvas drawing, can replace it later without a spec change (D18).

- **No fetch (D16).** The tile source is a custom `OpenSeadragon.TileSource`
  with the image's natural width and height and a tile size of 1,024. It
  overrides `downloadTileStart(context)`: it draws the tile's region of the
  asset page's `<img>` onto a new canvas, scaled to the tile's level, and
  calls `context.finish(canvas.getContext("2d"), null, "context2d")`. It
  overrides `downloadTileAbort` to do nothing. `getTileUrl` returns a
  string that is never fetched, used only as the cache key. OpenSeadragon
  6.1 accepts `context2d` data and calls only `downloadTileStart` to get a
  tile, so no request leaves the page. The `<img>` is same-origin, so
  drawing it does not taint the canvas.
- **Drawer.** `drawer: "canvas"`. The canvas drawer sizes its canvas in
  device pixels (container size × `OpenSeadragon.pixelDensityRatio`) and
  honours `imageSmoothingEnabled` through the 2D context's property of that
  name. WebGL is left out: its texture limits and its own filtering add
  risk for no gain here.
- **Sharp pixels (D9, D15, D18).** After each zoom change the renderer
  calls `viewer.drawer.setImageSmoothingEnabled(z < 1)`: smoothing off from
  100% up, on below it. With smoothing off, the canvas draws each device
  pixel in the colour of the image pixel under its centre, at any scale,
  141% included, so no colour is blended. At exactly 100% smoothing is off
  too: OpenSeadragon may place the image off whole device pixels, and only
  then does each device pixel still show exactly one image pixel, as the
  spec requires.
- **Device pixels (D10).** OpenSeadragon clamps its pixel density ratio to
  at least 1. The renderer sets `OpenSeadragon.getCurrentPixelDensityRatio`
  to return `window.devicePixelRatio` unclamped, so one canvas pixel is one
  device pixel at every ratio, including browser zoom below 100%.
  OpenSeadragon re-reads it on `resize` and resizes its canvas.
- **Zoom units.** The spec's zoom `z` is device pixels per image pixel.
  OpenSeadragon's image zoom is CSS pixels per image pixel. The renderer
  converts with `viewport.imageToViewportZoom(z ÷ ratio)` and back.
- **Limits.** `minZoomLevel` and `maxZoomLevel` are set from decision 3's
  fit and 800%, converted, and set again on each resize. `visibilityRatio:
  1` and `constrainDuringPan: true` stop panning when an image edge reaches
  the window's edge. OpenSeadragon's constraint keeps an image smaller than
  the window inside it but lets it move, so on each axis where the image
  fits, the renderer sets `panHorizontal` or `panVertical` to false and
  centres that axis after each change.
- **Animation.** Keys, buttons, double-click and resize call OpenSeadragon
  with `immediately: true`, so the view and the readout change at once.
  The wheel and pinch use OpenSeadragon's own handlers, which animate; the
  readout follows its `animation` and `animation-finish` events.
- **Turned off.** `showNavigationControl: false` (D7), `clickToZoom` and
  `dblClickToZoom` false for every pointer type (double-click is handled
  by the viewer, decision 4), and `canvas-key` handlers set
  `preventDefaultAction`, so OpenSeadragon's own keys, such as `r` to
  rotate and `f` to flip, do nothing. The viewer's keys (decision 4) are
  the only keys.
- **Alt text.** The renderer's container has `role="img"` and the Asset's
  name as `aria-label`, as the `<img>` has `alt`.

Alternatives:

- *The asset page's `<img>`, sized and placed in CSS pixels, with
  `image-rendering: pixelated` above 100%.* The previous plan. CSS Images 3
  lets a browser scale to a whole multiple by nearest neighbour and then
  smooth to the final size, so 141% may blend pixels. The canvas's
  `imageSmoothingEnabled = false` has no such allowance.
- *Our own canvas 2D drawing.* Exact control, but its own redraw loop,
  tiling, gestures and inertia. The user chose OpenSeadragon for now, and
  accepts this as a later pivot if OpenSeadragon proves wrong (D18).
- *OpenSeadragon's `type: "image"` tile source with the preview URL.* It
  loads the URL again with a new `Image`, which `Cache-Control: no-store`
  makes a second request (D16).
- *A CSS-transform zoom library,* such as `react-zoom-pan-pinch`. It scales
  in CSS pixels, with the same smoothing problem as `pixelated`.

### 3. Zoom maths live in a plain module

A new `web/src/viewerGeometry.ts` holds the zoom rules as pure functions of
the window size in CSS pixels, the image's natural size and the device
pixel ratio. A zoom `z` of 1 means 100%: one image pixel per device pixel.

- `fitZoom`: the largest `z` at which the whole image fits, capped at 1.
- `clampZoom`: `z` limited to fit…8.
- `stepZoom(z, direction)`: `z` times or divided by √2, then clamped.
- `cssScale(z, ratio)`: `z ÷ ratio`, the CSS pixels per image pixel.
- `zoomText(z)`: `Math.round(z × 100)` followed by `%`.
- `fitsAxis`: whether the zoomed image fits the window along an axis.

A computed zoom within 1e-9 of a limit or of 1 is treated as equal to it,
so `√2 × √2` from 100% reads `200%` and reaches 800% exactly. The viewer
component holds `z` in state, as the renderer last reported it, and asks
the renderer for each change.

### 4. Input: the renderer's gestures, the viewer's keys

- **Wheel and pinch.** OpenSeadragon's own handlers zoom around the pointer,
  or around the point between two fingers, and stop the page scrolling. A
  trackpad pinch arrives as a wheel event with `ctrlKey` in Chromium and
  Firefox, and as `gesturechange` in Safari; OpenSeadragon handles both.
  `zoomPerScroll` is tuned by hand.
- **Drag.** OpenSeadragon pans by pointer drag, with pointer capture, and
  ends the drag on `pointercancel`. The expanded image is OpenSeadragon's
  canvas, not an `<img>`, so a mouse drag cannot start the browser's own
  image drag.
- **Keys.** A `keydown` handler on the dialog: `+` and `=` zoom by √2 and
  `-` by 1/√2 around the window's centre; `0` fits; `1` sets zoom 1 around
  the centre; the arrow keys pan by one eighth of the window's width or
  height. Keys with Ctrl, Alt or Meta held are left to the browser, so
  browser zoom (Ctrl and `+`) still works. Escape is the dialog's `cancel`
  event (decision 1).
- **Double-click.** The renderer reports OpenSeadragon's
  `canvas-double-click` with its point. At fit, the viewer sets zoom 1
  around that point. At any other zoom, it fits.
- **Collapsed.** The asset page's own image has an `onClick` that expands,
  and `cursor: zoom-in`. It has no wheel, drag or key handlers, so it stays
  a plain image. It is not focusable; the `Expand` button is the keyboard
  path, which avoids two tab stops for one action.

### 5. The window and the device pixel ratio set fit

The viewer reads `window.innerWidth`, `window.innerHeight` and
`window.devicePixelRatio`, and listens for `resize`. Browser zoom fires
`resize` and changes `devicePixelRatio`. Moving a window to a display with
another ratio may not fire `resize`, so the viewer also listens with
`matchMedia("(resolution: <ratio>dppx)")` and re-arms the query on each
change; where `matchMedia` is missing, as in jsdom, it skips this. On a
change, the viewer tells the renderer to resize (OpenSeadragon's
`forceResize()`), and sets the zoom limits again. A view at fit stays at
fit; any other view keeps its zoom `z`, raised to the new fit if needed,
and is clamped again. Because `z` counts device pixels, 100% keeps its
meaning.

### 6. Expand shows only for an image that has loaded

`Picture` tracks three image states: loading, loaded and broken. The
`Expand` button shows only when loaded, because fit needs the image's
natural size (D13), and the renderer draws from the decoded image. The
viewer reads `naturalWidth` and `naturalHeight` from the asset page's
`<img>` through a ref, and passes the same element to the renderer.

### 7. The look: HTML drafts, then Penpot, then DESIGN.md

As the user chose (D11), and as the asset page did, the build starts by
drawing two or three HTML drafts of the expanded viewer in
`.workspace/image-viewer/`. Each uses `web/src/styles/tokens.css` and
DESIGN.md's gallery family. Each shows the `Collapse` and `Fit` buttons and
the zoom text in the mono face, floating over an image, and the `Expand`
button on the asset page. The user picks one. The picked draft is drawn on
the Penpot page `Options: image-viewer` with the `visual-options` skill,
after the tokens are copied in. Then DESIGN.md gains an `### Image viewer`
section under `## Components`, its `### Asset page` section gains the
`Expand` button (D17), and the Layout section's "asset viewer" becomes
"image viewer" (D12). Only then is the component styled. The task
that does this stops for the user's choice.

**Tokens this change adds:** none planned. Existing tokens cover the likely
needs: `obsidian-950` for the viewer's background, `obsidian-850` edged with
`obsidian-700` and `radius-8` for a floating control bar (DESIGN.md's
popover row and Shapes rule), the quiet button style, `color-focus-ring`,
and the mono face at `font-size-12` or `font-size-14` for the zoom text. If
the picked draft needs a token that does not exist, such as a translucent
bar surface, it goes into DESIGN.md first, `pnpm tokens` regenerates
`tokens.css`, and the build's notes say why no existing token fits.

### ADR candidates

None. Every choice here is client-side and inside one component. The one
new dependency, OpenSeadragon, is imported by one module behind a small
interface (decision 2), and the user chose it "for now", accepting a later
switch to another renderer (D18). Replacing it changes no spec, API or
stored data, so it is cheap to reverse. Zooming one full-resolution preview
with no tile pyramid is epic #356's shared decision, already recorded
there.

## Risks / Trade-offs

- [jsdom has no canvas, `showModal()`, `inert` or layout, so unit tests
  cannot run OpenSeadragon, prove that the viewer covers the top bar, or
  keep Tab inside] → The unit tests mock the renderer module and stub
  `showModal()` and `close()` to set `open`. They assert what the asset page
  owns, including the Tab wrapping handler and what each key asks the
  renderer for. The e2e journey runs the real renderer and proves covering
  (`document.elementFromPoint` at the top bar's position lands in the
  viewer), Tab and Shift+Tab containment, Escape, the wheel, a real mouse
  drag and the pixels in Chromium.
- [OpenSeadragon cannot avoid a second fetch, or cannot meet D7 to D10, in
  practice] → Reading OpenSeadragon 6.1.1's source, the plan found the hooks
  decision 2 uses: `downloadTileStart`, `context2d` tile data,
  `setImageSmoothingEnabled`, `getCurrentPixelDensityRatio` re-read on
  resize, `canvas-key` and `canvas-double-click` with
  `preventDefaultAction`, and per-axis `panHorizontal` and `panVertical`.
  If the build finds that any of them does not work as described, so that
  the image is fetched again or a rule in D7 to D10 cannot be met, it stops
  and asks the user, as the user asked (D18). It does not switch renderer
  on its own.
- [The canvas's CSS size times the ratio is not a whole number, such as a
  window 801 CSS pixels wide at ratio 1.5, so the browser rescales the
  canvas by a fraction of a pixel and blends] → The canvas sits at the
  window's top-left and fills it. Its device size is the window's, which is
  whole, so the rescale is at most one device pixel at the far edge. The
  e2e check samples a region away from the right and bottom edges, at a
  window of 800 by 600 and ratio 1.5.
- [A device pixel ratio below 1, from browser zoom below 100%, makes
  OpenSeadragon draw at CSS resolution by default, and the browser then
  shrinks the canvas] → The renderer overrides
  `getCurrentPixelDensityRatio` (decision 2). The e2e journey repeats the
  100% pixel check at a ratio of 0.75. If it fails, the build stops and asks
  the user.
- [A very large preview, such as 6,000 by 4,000 pixels, makes many tiles]
  → Tiles are cut from the decoded image on demand, 1,024 pixels square,
  and OpenSeadragon draws only those in view. The build tries such an
  image by hand at 800% and at fit, and notes the result on the task line.
- [The preview is a JPEG, so its pixels differ from the uploaded pattern]
  → The e2e check compares with the decoded image, read from the asset
  page's own `<img>` on a canvas, not with the uploaded pattern. A flat
  region would pass any check, so the pattern is busy: neighbouring pixels
  differ clearly, and a blended pixel would match neither neighbour. The
  check allows a small colour tolerance for the screenshot's encoding,
  smaller than the difference between neighbours.
- [Chromium may close a modal dialog on a repeated Escape without a
  cancelable `cancel`] → The `close` handler runs the same collapse path, so
  state and focus stay right.
- [Clicking the collapsed image to expand might surprise someone who meant
  only to click] → Collapse is one key or one click away, and nothing is
  lost.

## Migration & Rollback

N/A. Nothing changes shape: no data, schema, API or setting. Rolling back is
reverting the web change.

## Open Questions

- The wheel and trackpad zoom rate (`zoomPerScroll`, decision 4) is tuned
  by hand during the build. The spec fixes only the direction, the anchor
  point and the limits.

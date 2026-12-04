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
  100% up once full-resolution tiles cover the view, so pixels are sharp at
  every zoom; until then it draws what is ready, smoothed, under a loading
  indicator (D18, D24). It draws from the
  `<img>` the asset page already loaded, and fetches nothing (D16).
- Zoom maths in plain functions with no React, DOM or OpenSeadragon, so the
  rules in the spec (fit capped at 100%, 800%, √2 steps, the meaning of
  100%, the readout) live in one place.
- Real-browser proof of the facts jsdom cannot show: the viewer covers the
  top bar, Tab stays inside it, the wheel and drag behave as the spec says,
  100% is one device pixel, pixels are sharp above 100% once full
  resolution has loaded and smoothed below it, and no frame is blank.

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
  pan and zoom within the limits, a double-click keeps its point under the
  pointer, and the pixels on screen match the decoded image. It uploads a
  generated PNG of about 1,600 by 1,200 pixels with a busy pattern, larger
  than its window on both axes and larger than one 1,024-pixel tile, and a
  wide PNG of 3,200 by 200 pixels whose zoomed height fits the window. The
  Safari pinch module has its own unit tests in
  `web/src/safariPinch.test.ts`, with synthetic gesture events, and a
  browser check in Playwright's WebKit project (D22), which the journey's
  config and `scripts/e2e.sh` gain. The Chromium checks go in
  `web/e2e/upload.spec.ts`, after its existing tests, in its serial run, so
  they use the instance that run claimed, and sign in with `Sign in`. The
  Safari check goes in its own file, `web/e2e/image-viewer.webkit.spec.ts`.
  The `chromium` project ignores `*.webkit.spec.ts`; the `webkit` project
  matches only that pattern and lists `dependencies: ["chromium"]`, so
  Playwright runs the whole Chromium run first, whichever project is
  asked for, and file order does not matter. In the runner's check mode
  (`SIDEREAL_E2E_RUNNER_CHECK` set, used by `scripts/e2e-runner-check.sh`),
  the config does not register the `webkit` project at all, so only the
  Chromium runner fixture runs, as today (D24). The Safari check signs in
  with `Sign in` and opens the large image that the Chromium run uploaded.
  A 4,800 by 3,600 PNG, the huge image, at fit 25% in the journey's window,
  is uploaded for the cold-zoom and fit-quality checks. The token test
  in `AssetPage.test.tsx`, which checks that a stylesheet uses only
  DESIGN.md tokens, is reused for the viewer's stylesheet.

## Scrutiny Tier & Blast Radius

- **Tier:** medium. One subsystem, the web app's asset page. It adds one
  runtime dependency, OpenSeadragon, used only inside the image viewer. No
  contract, schema, API or authorization changes. The care goes into
  device pixels, smoothing, and keyboard and focus behaviour.
- **Blast radius:** `web/src/AssetPage.tsx` and `AssetPage.css`, a new image
  viewer component, renderer module, Safari pinch module, stylesheet and geometry module in
  `web/src/`, `web/package.json` and the lock file, `DESIGN.md`, possibly
  `web/src/styles/tokens.css`, and the e2e journey. The journey gains a
  WebKit project: `web/playwright.config.ts`, `scripts/e2e.sh` (which
  installs the browser) and the `e2e` job in `.github/workflows/ci.yml`
  (which installs its system libraries). The WebKit project runs only the
  Safari pinch check, so the rest of the journey's run time is unchanged.
  The Library, the server and the database are untouched.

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

- **Opening without a blank frame (D21).** OpenSeadragon draws its first
  frame on a later animation frame than `showModal()`, even with its tiles
  in memory. So the dialog also holds a placeholder `<canvas>`, above the
  renderer's container. Before `showModal()`, the viewer sizes it to the
  window in device pixels and draws the asset page's `<img>` on it at fit
  (`drawImage` of the decoded image: no request). It follows the same rule
  as the renderer (D9): it places the image where the renderer will, at
  the position `viewerGeometry` gives for fit, centred, in device pixels,
  fractions included; when fit is below 100% it draws with smoothing on
  and `imageSmoothingQuality` `"high"`, and when fit is exactly 100% it
  draws with smoothing off, so each device pixel shows one decoded pixel
  and the hand-over to the renderer does not change a pixel. Fit is at
  most 100%, so this is what the first frame shows.
  The renderer reports `ready` from its `update-viewport` handler, which
  runs straight after each draw, the first time both of these hold for the
  frame just drawn: its tiles covered the view completely (decision 2,
  "Coverage, from one tile selection"), and no resize is pending (decision
  5). Coverage is worked out from the same tile list the frame drew, after
  the handler corrected the view and called `world.update(true)`, so it
  describes the view that was drawn, not an earlier one that a resize or
  correction replaced. Only then does the viewer remove the placeholder.
- **A resize while opening (D24).** While the placeholder shows, the
  viewer's resize path (decision 5) also redraws it: it sizes the
  placeholder to the new window in device pixels, clears it, and draws the
  image again at the new fit and position, with the same smoothing rule.
  The redraw runs in the same task as the resize event, before the next
  frame is painted. So the image is in view on every frame from the press
  to `ready`, at the fit for the window of that frame, with nothing of it
  beyond the new fit's edges.
- **Opening that does not finish.** The viewer's timer (decision 2, "Full
  resolution that does not arrive") starts at the press of `Expand`. If
  `ready` has not come in 5 seconds, the placeholder stays, and the error
  and `Retry` show over it. Until `ready`, each frame the renderer reports
  draws the placeholder again at the renderer's view when that view has
  changed, smoothed away from fit, and the placeholder lets pointer events
  through to the renderer. So the keys, the wheel and a drag show their
  effect while it stays.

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
  control can still leave for the browser's own controls. The viewer's
  `keydown` handler therefore owns every Tab while expanded. It listens on
  `document`, in the capture phase, only while expanded, so it sees every
  key even when a click has left focus on the document's body. It calls
  `preventDefault()` and moves focus itself between the viewer's buttons,
  in order: `Collapse`, `Fit`, and `Retry` while it shows (D24). From any
  other focused element, Tab moves to the first and Shift+Tab to the last.
  The zoom readout and the loading indicator are text, not tab stops.
- **OpenSeadragon's canvas takes no focus (D21).** A click on the image
  makes OpenSeadragon call `focus()` on its canvas element, which a
  `tabIndex` of -1 still allows. The renderer passes `tabIndex: ""`, which
  makes OpenSeadragon set no `tabindex` at all, so the element cannot be
  focused, by Tab or by script. OpenSeadragon's types declare `tabIndex`
  as a number only, so the renderer passes it through the typed boundary
  (decision 2, "One typed boundary"). A `mousedown` handler on the
  renderer's container calls `preventDefault()`, so a click does not move
  focus off the focused button. As a guard, a `focusin` handler on the
  dialog moves focus to `Collapse` if it ever lands anywhere but the
  viewer's buttons. The keys still work, because the viewer's `keydown` handler
  listens on `document` while expanded.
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
which returns `{ zoomTo, zoomBy, panBy, fit, resize, retry, view, destroy }`, in the
units of decision 3. Everything below lives inside it, so the asset page
and its tests never see OpenSeadragon, and another renderer, such as our
own canvas drawing, can replace it later without a spec change (D18).

- **No fetch (D16).** The tile source is a custom `OpenSeadragon.TileSource`
  with the image's natural width and height and a tile size of 1,024. It
  overrides `downloadTileStart(context)`: it draws the tile's region of the
  asset page's `<img>` onto a new canvas, scaled to the tile's level, with
  `imageSmoothingQuality` `"high"` for every level below full resolution
  (these are OpenSeadragon's pre-shrunk image levels, each half the size of
  the one above), and
  calls `context.finish(canvas.getContext("2d"), null, "context2d")`. It
  overrides `downloadTileAbort` to do nothing. `getTileUrl` returns a
  string that is never fetched, used only as the cache key. OpenSeadragon
  6.1 accepts `context2d` data and calls only `downloadTileStart` to get a
  tile, so no request leaves the page. The `<img>` is same-origin, so
  drawing it does not taint the canvas.
- **Drawer.** The canvas drawer, through a subclass of
  `OpenSeadragon.CanvasDrawer` passed as `drawer`. The canvas drawer sizes
  its canvas in device pixels (container size ×
  `OpenSeadragon.pixelDensityRatio`) and honours `imageSmoothingEnabled`
  through the 2D context's property of that name. Two of its defaults break
  the one-pixel mapping, so the renderer turns them off (issue #561):
  - *Tile stretching.* For a tile source with no overlap, OpenSeadragon
    draws every tile one CSS pixel larger than its place, because the
    canvas drawer's `minimumOverlapRequired()` returns true. At 100% and a
    ratio of 1.5, a 1,024-pixel tile would cover 1,025.5 device pixels. The
    subclass overrides `minimumOverlapRequired()` to return false, so each
    tile covers exactly its own place.
  - *Tile-edge merging.* Above `smoothTileEdgesMinZoom` (1.1 by default)
    the canvas drawer draws the tiles at about 100% on a second canvas and
    scales that canvas up, which resamples every pixel. The renderer sets
    `smoothTileEdgesMinZoom: Infinity`, so tiles are always drawn straight
    onto the viewer's canvas.

  The subclass also keeps its 2D context's `imageSmoothingQuality` at
  `"high"`, so a smoothed frame is resampled at the best quality the
  browser offers. Setting the canvas's `width` or `height` resets every
  property of its 2D context. OpenSeadragon's `_prepareNewFrame()` does
  this on each resize, then restores only `imageSmoothingEnabled`, through
  `_updateImageSmoothingEnabled(context)`. So the subclass overrides
  `_updateImageSmoothingEnabled(context)`: it calls the original and then
  sets `context.imageSmoothingQuality = "high"`. OpenSeadragon calls it
  after every change of the backing store and every change of the
  smoothing setting, before it draws a tile, so no smoothed frame is drawn
  at the default quality (D24). OpenSeadragon draws the level whose render ratio is
  between 0.5 and 1 on top (its `minPixelRatio` of 0.5), so no tile is
  shrunk more than twofold at draw time, and fine detail at fit shows as
  its average, with no moiré (D9).

  Both settings rely on OpenSeadragon's internals, not its documented
  options; the browser pixel checks (task 4.3) sample across a tile edge to
  catch a break. WebGL is left out: when WebGL fails, OpenSeadragon falls
  back to the canvas drawer with stretching on again, and its texture
  limits and own filtering add risk for no gain here.
- **The pre-draw hook (D21).** OpenSeadragon's update loop moves the
  view one animation step, raises `viewport-change`, and only then draws;
  its `animation` event comes after the draw. So everything that must hold
  for the frame being drawn runs in one `viewport-change` handler: the pan
  clamp, the zoom limits and the smoothing switch below. In that handler
  the renderer reads the current (animating) zoom and centre and clamps
  them. It corrects the two differently, so that a correction never cuts
  a wheel or pinch zoom short:
  - *The centre.* If the clamped centre differs, the handler sets only the
    centre, with `viewport.panTo(centre, true)`. That resets the two
    centre springs and leaves the zoom spring, its target and the zoom
    point alone, so the animation goes on to the zoom the wheel asked for.
    On the next step OpenSeadragon moves the centre again to keep the zoom
    point still, and the handler clamps it again, before that frame is
    drawn.
  - *The zoom.* The handler calls `zoomTo` only when the frame's zoom is
    outside fit…800%. It then sets the limit with `immediately: true`.
    That replaces the spring's target, which is correct here: the target
    lay beyond a limit the zoom cannot pass. `zoomTo` with the frame's own
    zoom is never called, because it would reset the spring's target to
    that step and drop the zoom point.

  OpenSeadragon places the tiles for a
  frame in `world.update()`, which runs before `viewport-change`. So when
  the handler moved the view, it then calls `viewer.world.update(true)`,
  which places the tiles again for the corrected view before the draw.
  The readout follows the same handler.
- **Coverage, from one tile selection (D24).** OpenSeadragon says
  `getTilesToDraw()` is to be called once per frame, and the canvas
  drawer's `_drawTiles(tiledImage)` already calls it. So the subclass reads
  the list only there: in its `draw(tiledImages)` it wraps each tiled
  image's `getTilesToDraw` for the length of that one frame. When
  OpenSeadragon's `_drawTiles` calls it, the wrapper calls the original
  once, works out the frame's coverage from the list it returns, sets the
  frame's smoothing ("Sharp pixels" below), and returns the same list, which
  OpenSeadragon then draws. After `super.draw()` the wrapper is removed.
  Coverage is complete when every tile of the grid that the view needs, at
  the level the frame needs, is in the list and loaded: at a zoom `z` of 1
  or more that level is the top one (full resolution); below 1 it is the
  level OpenSeadragon draws on top, whose render ratio is between 0.5 and
  1. The grid is the tiles of that level that the view's image rectangle
  overlaps, worked out from the viewport's bounds and the tile size. An
  empty list, a partial list, or a list with lower-level tiles in place of
  any top-level tile is not complete. The subclass records, for the frame,
  whether coverage was complete.
- **Full resolution from 100% up (D9, D24).** Below a render ratio of 0.5,
  OpenSeadragon does not load full-resolution tiles. A 4,800 by 3,600
  image at fit in an 800 by 600 window at ratio 1.5 is at 25%, so pressing
  `1` reaches 100% with only lower levels loaded. Nothing is held back:
  OpenSeadragon draws every frame with the tiles it has ready, lower levels
  under higher ones, as usual. While a frame at `z` of 1 or more is not
  complete, the frame is drawn smoothed, so the lower-level tiles show as a
  soft image, not as large blocks, and the viewer shows the loading
  indicator. OpenSeadragon has queued the top-level tiles; they are cut
  from the decoded image in memory, and when they load it draws again. The
  first complete frame is drawn sharp, and the indicator goes.
- **Full resolution that does not arrive (D24).** A tile can fail, and
  OpenSeadragon then never asks for it again, so coverage could stay
  incomplete for ever. The viewer, not the renderer, runs a timer: it
  starts when a reported frame at `z` of 1 or more is not complete (or at
  the press of `Expand`, decision 1), and stops when a complete frame is
  reported or the zoom goes below 1. After 5 seconds it shows an error,
  `This image could not be shown at full resolution.`, and a `Retry`
  button, over the image, which stays in view, smoothed. The keys,
  `Collapse` and `Fit` keep working. `Retry` hides the error, calls the
  renderer's `retry()`, which calls `tiledImage.reset()` (OpenSeadragon
  forgets every tile, failed ones included, and loads the view's tiles
  again from the `<img>`, with no request) and `viewer.forceRedraw()`, and
  starts the timer again. The timer lives in the viewer so the component
  tests can drive it with fake timers and a mocked renderer.
- **What was drawn.** After each draw, OpenSeadragon raises
  `update-viewport`. The renderer then reports the drawn frame to its
  caller: the zoom `z`, the centre, whether smoothing was on, and whether
  coverage was complete. The viewer shows `z` in the readout, the loading
  indicator while `z` is 1 or more and coverage is not complete, and writes
  the frame to the dialog's `data-zoom`, `data-centre`, `data-smoothing`
  and `data-complete` attributes, so the browser journey can check every
  drawn frame, not only the last. The journey reads the renderer's canvas
  pixels in the same moment, so it checks what was drawn, not only what
  was reported.
- **Sharp pixels (D9, D15, D18, D24).** When the frame's tile list is read
  (above), before any tile is drawn, the renderer calls
  `viewer.drawer.setImageSmoothingEnabled(z < 1 || !complete)` for that
  frame's zoom `z` and coverage: smoothing off at and above 100% once full
  resolution covers the view, and on, at high quality, below 100% or while
  full resolution loads. The `viewport-change` handler also sets it for
  the frame's zoom, assuming coverage is complete, so the value is right
  even before the list is read. With smoothing off, the canvas draws each
  device pixel in the colour of the image pixel under its centre, at any
  scale, 141% included, so no colour is blended. At exactly 100% smoothing
  is off too (D9): OpenSeadragon may place the image off whole device
  pixels, and only with smoothing off does each device pixel still show
  exactly one image pixel, as the spec requires. The opening placeholder
  follows the same rule (decision 1).
- **Device pixels (D10).** OpenSeadragon keeps the ratio it draws with in
  `OpenSeadragon.pixelDensityRatio`. It sets that value once, when the
  module loads, clamped to at least 1, and refreshes it only on its own
  `resize` handler; `forceResize()` does not refresh it. So the renderer
  sets it by hand (issue #562):
  - It replaces `OpenSeadragon.getCurrentPixelDensityRatio` with a function
    that returns `window.devicePixelRatio` unclamped, so OpenSeadragon's own
    `resize` handler never writes back a clamped value.
  - Before it creates the viewer, and on every change of the ratio
    (decision 5), it sets `OpenSeadragon.pixelDensityRatio` to
    `window.devicePixelRatio` and then calls `forceResize()`, so the canvas
    is resized at the new ratio.
  - The package's types declare `pixelDensityRatio` as a `const`. The
    renderer writes it only through `setPixelDensityRatio(ratio)`, in the
    typed boundary below.

  One canvas pixel is then one device pixel at every ratio, including
  browser zoom below 100%. `pixelDensityRatio` is shared by every
  OpenSeadragon viewer on the page; the app has only this one.
- **Zoom units.** The spec's zoom `z` is device pixels per image pixel.
  OpenSeadragon's image zoom is CSS pixels per image pixel. The renderer
  converts with `viewport.imageToViewportZoom(z ÷ ratio)` and back.
- **Limits.** `minZoomLevel` and `maxZoomLevel` are set from decision 3's
  fit and 800%, converted, and set again on each resize. Panning limits are
  the renderer's own, not OpenSeadragon's `constrainDuringPan`: that option
  drops a drag step's whole movement on an axis when the step would cross
  the edge, so a fast drag stops short of the edge. Instead, the renderer
  handles `canvas-drag` itself (`preventDefaultAction`), pans by the drag's
  movement, and then sets the centre to `clampCentre` from decision 3,
  immediately. `clampCentre` stops each axis exactly at the edge where the
  image is larger than the window, and centres each axis where it fits, so
  a drag on a fitting axis does not move it. The same clamp runs in the
  `viewport-change` handler, before every frame is drawn, so it covers the
  arrow keys, the zoom calls and each animation step of the wheel and
  pinch. OpenSeadragon's own `visibilityRatio` constraint, which allows
  some empty space, is not relied on. Flick (pan inertia) is turned off,
  so nothing moves after the pointer is released or the drag is cancelled.
- **Animation.** Keys, buttons, double-click and resize call OpenSeadragon
  with `immediately: true`, so the view and the readout change at once.
  The wheel and pinch use OpenSeadragon's own handlers, which animate;
  each step passes through the `viewport-change` handler before it is
  drawn.
- **Ready.** The renderer reports `ready` once, after the first complete
  frame with no resize pending (decision 1 says why).
- **One typed boundary (D24).** OpenSeadragon's types do not declare every
  hook the renderer uses: `tabIndex` is typed as a number only;
  `CanvasDrawer` and `DrawerBase` declare neither `draw()` nor `context`,
  nor `_updateImageSmoothingEnabled`; `TiledImage` does not declare
  `getTilesToDraw()`; and `pixelDensityRatio` is a `const`. The renderer
  declares all of these in one block at its top: an interface for the
  drawer hooks (`draw(tiledImages)`, `context`,
  `_updateImageSmoothingEnabled(context)`), one for the tiled image's
  `getTilesToDraw()` and its tile fields (`level`, `x`, `y`, `loaded`),
  `unfocusableCanvas()`, which returns `{ tabIndex: "" }`, and
  `setPixelDensityRatio(ratio)`. Each is a single cast from OpenSeadragon's
  pinned types, with a comment naming its issue. No other line of the
  renderer casts an OpenSeadragon type, and `pnpm typecheck` checks the
  subclass against these declarations.
- **Turned off.** `showNavigationControl: false` (D7), `clickToZoom` and
  `dblClickToZoom` false for every pointer type (double-click is handled
  by the viewer, decision 4), and `canvas-key` handlers set
  `preventDefaultAction`, so OpenSeadragon's own keys, such as `r` to
  rotate and `f` to flip, do nothing. With `tabIndex: ""` its canvas
  element is not focusable (decision 1), so it receives no keys anyway.
  The viewer's keys (decision 4) are the only keys.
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
- `clampCentre(centre, z, …)`: the image point to show at the window's
  centre, limited on each axis so the image's edge does not pass the
  window's edge, or set to the image's middle on an axis where the image
  fits.

A computed zoom within 1e-9 of a limit or of 1 is treated as equal to it,
so `√2 × √2` from 100% reads `200%` and reaches 800% exactly. The viewer
component holds `z` in state, as the renderer last reported it, and asks
the renderer for each change.

### 4. Input: the renderer's gestures, the viewer's keys

- **Wheel and pinch.** OpenSeadragon's own handlers zoom around the pointer,
  or around the point between two fingers on a touch screen, and stop the
  page scrolling. A trackpad pinch arrives as a wheel event with `ctrlKey`
  in Chromium and Firefox, which OpenSeadragon handles. `zoomPerScroll` is
  tuned by hand.
- **Safari trackpad pinch.** Safari sends a trackpad pinch as
  `gesturestart`, `gesturechange` and `gestureend`. OpenSeadragon only calls
  `preventDefault()` on these, so the pinch would zoom neither the page nor
  the image. A small module, `web/src/safariPinch.ts`, listens for them on
  the renderer's container: on `gesturestart` it notes the zoom; on each
  `gesturechange` it asks the renderer to zoom to that zoom times the
  event's `scale`, clamped, around the event's `clientX` and `clientY`,
  immediately. It relies on Safari's non-standard events (issue #563).
  OpenSeadragon itself calls `preventDefault()` on `gesturestart` and
  `gesturechange` in WebKit, so in a real browser a cancelled event does
  not show that the app cancelled it. The proof is split (D24):
  - The unit tests in `web/src/safariPinch.test.ts` run in jsdom, with no
    OpenSeadragon, and dispatch synthetic `gesturestart`, `gesturechange`
    and `gestureend` on a bare container: each event's `defaultPrevented`
    is true, so the app's handler cancels all three. They also check the
    zoom and point asked for.
  - The WebKit browser check (D22) runs against the real renderer and page:
    it sends the gesture events at a point over the image and checks the
    app's behaviour: the zoom rises to the expected value and the image
    point under that point stays there. OpenSeadragon has no zoom on these
    events, so only the app's handler can make that happen.

  WebKit on Linux may not deliver real `gesture*` events from a trackpad,
  and Playwright has no way to send a real trackpad pinch, so these events
  are synthetic. The check's evidence says so, and #563 stays open for a
  check on real Safari.
- **Touch pinch.** OpenSeadragon handles a two-finger touch pinch on its
  own path (`canvas-pinch`), separate from the wheel. The browser journey
  sends a two-finger pinch in Chromium with touch enabled, through the
  Chrome DevTools Protocol's `Input.dispatchTouchEvent`, and checks that
  the zoom rises around the point between the fingers, within the limits.
- **Drag.** OpenSeadragon tracks the pointer drag, with pointer capture, and
  ends it on `pointercancel`; the renderer applies the movement and the
  pan limits (decision 2). The expanded image is OpenSeadragon's canvas,
  not an `<img>`, so a mouse drag cannot start the browser's own image
  drag.
- **Keys.** The viewer's `keydown` handler, on `document` while expanded
  (decision 1): `+` and `=` zoom by √2 and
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
change, the viewer tells the renderer to resize. A view at fit stays at
fit; any other view keeps its zoom `z`, raised to the new fit if needed,
and is clamped again. Because `z` counts device pixels, 100% keeps its
meaning.

OpenSeadragon's `forceResize()` only marks a resize as due. On its next
update, its own resize step calls `zoomTo` with a ratio of the old and new
window sizes, after any zoom the renderer set, and its `after-resize` event
fires before that `zoomTo`. So the renderer does not set the view right
after `forceResize()` (D21):

1. It saves the view it must keep: at fit, or the device-pixel zoom `z`
   and the image point at the window's centre.
2. It sets `OpenSeadragon.pixelDensityRatio` to the new ratio (decision 2)
   and calls `forceResize()`.
3. It marks a resize as pending. On the next `viewport-change`, which
   OpenSeadragon raises after its resize step and before it draws, the
   handler sets the zoom limits for the new window and ratio, then sets the
   saved view again (fit, or `z` raised to the new fit, at the saved
   centre, clamped), immediately, and clears the mark.

While the opening placeholder shows, the same resize path redraws it at
the new fit (decision 1).

The first frame drawn after the resize therefore already shows the saved
view. The browser journey checks this with the real renderer (task 4.3):
narrowing the window at 400% keeps `400%`, and a live change of the ratio at
100% keeps one device pixel per image pixel.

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
the zoom text in the mono face, floating over an image, the loading
indicator and the error with its `Retry` button (D24), and the `Expand`
button on the asset page. The user picks one. The picked draft is drawn on
the Penpot page `Options: image-viewer` with the `visual-options` skill,
after the tokens are copied in. Then DESIGN.md gains an `### Image viewer`
section under `## Components`, its `### Asset page` section gains the
`Expand` button (D17), and the Layout section's "asset viewer" becomes
"image viewer" (D12). DESIGN.md's rules must also hold for the expanded
state, as the `asset-page` delta does (D19):

- `### Top bar`: "Every screen starts with one bar" gains an exception: the
  bar is hidden while the asset page's image is expanded.
- `### Asset page`: its rules on the top bar, "only the image and the
  column" and the name and facts hold while the image is collapsed; while
  it is expanded, the `### Image viewer` section says what shows. "The
  image is shown whole, uncropped" stays true: zoomed in, parts of the
  image are only out of view, not cut off. Only then is the component styled. The task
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
switch to another renderer (D18). Its workarounds are tracked as issues
#561, #562 and #563, not as records. Replacing it changes no spec, API or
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
  `setImageSmoothingEnabled`, `canvas-key`, `canvas-drag` and
  `canvas-double-click` with `preventDefaultAction`. If the build finds
  that any of them does not work as described, so that the image is
  fetched again or a rule in D7 to D10 cannot be met, it stops and asks the
  user, as the user asked (D18). It does not switch renderer on its own.
- [Three workarounds rely on OpenSeadragon's internals, which a later
  OpenSeadragon release may change without notice] → Each is filed as its
  own issue, and each has a test that fails when it breaks:
  - **#561, tile stretching and tile-edge merging:** the canvas drawer
    subclass that overrides `minimumOverlapRequired()`, and
    `smoothTileEdgesMinZoom: Infinity` (decision 2). The browser pixel
    checks sample a region that straddles a tile corner. A further risk:
    the browser may smooth a tile's edge when it is drawn at a fraction of
    a device pixel, even with smoothing off; the same checks catch that.
  - **#562, the stale pixel ratio:** setting
    `OpenSeadragon.pixelDensityRatio` by hand (decision 2). The browser
    pixel check at a ratio of 0.75 catches a break.
  - **#563, Safari trackpad pinch:** `web/src/safariPinch.ts` (decision 4),
    checked by unit tests and by a WebKit browser check, both with
    synthetic gesture events (D22). Neither proves a real trackpad on real
    Safari; #563 stays open for that, and the task's evidence says so.

  More choices lean on how OpenSeadragon 6.1.1 works inside, and each
  has a check:

  - **The update order:** `world.update()`, then `viewport-change`, then
    the draw, then `update-viewport` (decisions 2 and 5). The renderer
    clamps the view in `viewport-change`, by the centre alone unless the
    zoom is past a limit, and places the tiles again with
    `world.update(true)`. The journey's frame-by-frame pixel checks of a
    wheel zoom out from an edge (which must also reach its full zoom), a
    wheel step across 100% and a resize at 400% fail if the order changes
    (tasks 4.2 and 4.3).

  Plan review round 6 found six more places where OpenSeadragon's
  internals or types shape the plan. Each is its own risk, with its own
  check (D24):

  - **Coverage at full resolution (round 6, finding 1).** An earlier plan
    held back any frame at 100% or above that had lower-level tiles in it.
    That let an empty or partial frame through, could hold the old frame
    for ever after a tile failed, and read `getTilesToDraw()` twice a
    frame, against OpenSeadragon's "once per frame". Now every frame is
    drawn; coverage of the view's tile grid is worked out from the one
    list OpenSeadragon's `_drawTiles` reads, through a per-frame wrapper;
    an incomplete frame at 100% or above is drawn smoothed under a loading
    indicator; and the viewer's 5-second timer shows an error with `Retry`,
    which calls `tiledImage.reset()` (decision 2). This relies on
    `_drawTiles` calling `getTilesToDraw()` once per tiled image, on the
    fields of each tile, and on `reset()` clearing failed tiles. Checks:
    the journey's cold zoom from 25% to 100% checks every frame's pixels
    and the indicator, and that a complete sharp frame arrives (task 4.3);
    the component tests drive the timer and `Retry` (task 3.3).
  - **The placeholder on a resize while opening (finding 2).** The
    placeholder is drawn by the app, not OpenSeadragon, so a resize while
    the first tiles load would leave it at the old fit. The resize path
    redraws it (decisions 1 and 5). Check: task 4.1 samples the new fit's
    area and just outside its edges on every frame until `ready`.
  - **Smoothing quality after a resize (finding 3).** Resizing the canvas
    resets its 2D context, and OpenSeadragon restores only
    `imageSmoothingEnabled`. The drawer subclass overrides the private
    `_updateImageSmoothingEnabled(context)` to set `imageSmoothingQuality`
    `"high"` again (decision 2). Check: task 4.3 repeats the stripe check
    after a resize at fit.
  - **A blank frame passing the pixel checks (finding 4).** A cleared
    canvas reads as transparent pixels, which can pass for the viewer's
    background. Every pixel check asserts full alpha (255) and the expected
    image colours of the opaque fixtures (tasks 4.1 to 4.3).
  - **WebKit and the runner's check mode, and OpenSeadragon's own gesture
    cancelling (finding 5).** The `webkit` project is not registered in
    check mode (Test Seams). OpenSeadragon cancels `gesturestart` and
    `gesturechange` itself in WebKit, so the browser check asserts only the
    app's zoom and zoom point, and the jsdom unit test, with no
    OpenSeadragon, proves the app cancels all three events (decision 4).
    #563 stays open for real Safari.
  - **Gaps in OpenSeadragon's types (finding 6).** `tabIndex`, the
    drawer's `draw()`, `context` and `_updateImageSmoothingEnabled`, the
    tiled image's `getTilesToDraw()` and `pixelDensityRatio` are declared
    in one typed boundary in the renderer (decision 2). Check: `pnpm
    typecheck` against the pinned types (task 2.2); the journey checks that
    a click on the image leaves focus on a viewer button (task 4.1).

  Together with #561, #562 and #563, these six are part of the case for
  building our own canvas renderer later: each is a place where the plan
  works around OpenSeadragon rather than with it.

  `openseadragon` is pinned to an exact version in `web/package.json`, so
  an upgrade is a deliberate change that runs these tests. If a workaround
  breaks and cannot be mended, the pivot is our own canvas 2D renderer
  behind the same `createRenderer` interface (D18), after asking the user.
- [The canvas's CSS size times the ratio is not a whole number, such as a
  window 801 CSS pixels wide at ratio 1.5, so the browser rescales the
  canvas by a fraction of a pixel and blends] → OpenSeadragon rounds the
  canvas's backing size to whole device pixels (1,202 for 801 CSS pixels at
  1.5), and the browser maps that backing store onto a CSS box of 1,201.5
  device pixels. How the browser maps it is not known from the source, so
  it is not assumed: the journey resizes the window to 801 by 601 CSS
  pixels at ratio 1.5 and repeats the `100%` and `400%` checks across the
  tile corner and in the window's interior (task 4.3). If they fail, the
  build notes it and stops for the user, as for any check of D10 or D15.
- [A device pixel ratio below 1, from browser zoom below 100%, makes
  OpenSeadragon draw at CSS resolution by default, and the browser then
  shrinks the canvas] → The renderer sets `OpenSeadragon.pixelDensityRatio`
  by hand (decision 2, issue #562). The e2e journey repeats the 100% pixel
  check at a ratio of 0.75. If it fails, the build stops and asks the user.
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

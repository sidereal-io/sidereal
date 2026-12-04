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
  `HTMLDialogElement.showModal()`, no `inert` and no canvas. The browser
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
- Zoom and pan maths in plain functions with no React or DOM, so the rules
  in the spec (fit, 800%, pan limits, anchor points, device pixels) live in
  one place.
- Real-browser proof of the facts jsdom cannot show: the viewer covers the
  top bar, Tab stays inside it, 100% is one device pixel, and pixels are
  sharp above 100%.

**Non-Goals:**

- The browser's own fullscreen mode (D3).
- A tile pyramid, or any image other than the one the asset page shows
  (D1).
- Rotation, comparing two images, or a histogram or screen stretch.
- Keeping zoom or pan anywhere (D5).
- Touch layouts for phones beyond what pinch and drag give: DESIGN.md has
  mobile layouts as a non-goal.

## Test Seams

- **Primary test seam:** the asset page's component tests in
  `web/src/AssetPage.test.tsx` (Vitest, jsdom, Testing Library). They render
  `AssetPage` with a mocked `fetch`, then drive the image viewer by keys,
  wheel, pointer and double-click events, and assert the image's inline
  size and position in CSS pixels, the zoom text, the buttons and focus.
  The tests set `window.innerWidth`, `window.innerHeight`,
  `window.devicePixelRatio` and the image's `naturalWidth` and
  `naturalHeight`, and stub `showModal()` and `close()`, which jsdom lacks.
- **Existing seams reused:** the browser journey in `web/e2e/upload.spec.ts`
  (or a sibling file in `web/e2e/` on the same stack) for what jsdom cannot
  show: the viewer covers the top bar, Tab and Shift+Tab stay in it, Escape
  collapses, Back leaves the page, and no second image request is sent. It
  uploads a generated PNG of about 1,600 by 1,200 pixels with a busy
  pattern, larger than its window on both axes. At a device pixel ratio of
  1.5 it compares screenshots taken at device scale with the decoded image
  at 100%, 400% and 141% (D15). The decoded image is the viewer's own
  `<img>` drawn onto a canvas in the page, so the test makes no request of
  its own and compares with what the browser decoded, JPEG preview
  included. The token test in `AssetPage.test.tsx`, which checks that a
  stylesheet uses only DESIGN.md tokens, is reused for the viewer's
  stylesheet.

## Scrutiny Tier & Blast Radius

- **Tier:** medium. One subsystem, the web app's asset page, on established
  patterns. No contract, schema, API, authorization or dependency changes.
  The care goes into the zoom maths and keyboard and focus behaviour.
- **Blast radius:** `web/src/AssetPage.tsx` and `AssetPage.css`, a new image
  viewer component, stylesheet and geometry module in `web/src/`,
  `DESIGN.md`, possibly `web/src/styles/tokens.css`, and the e2e journey.
  The Library, the server and the database are untouched.

## Decisions

### 1. The asset page's image lives in a `<dialog>` that expands

`Picture` always renders a `<dialog>` holding the asset page's one `<img>`.
While the dialog is closed, the stylesheet overrides the browser's
`dialog:not([open]) { display: none }`: the closed dialog shows in the page
as the image frame, with no margin, border, padding or background of its
own. Expanding calls `showModal()`; collapsing calls `close()`. The `<img>`
keeps its place in the React tree in both states, so React never remounts
it, and only its class and inline style change. The viewer therefore shows
the image the page already loaded, and sends no second request (D16).

An open modal dialog goes in the browser's top layer, above everything,
including `App`'s top bar. The rest of the document becomes inert: it
cannot be clicked or focused. Open, the dialog is styled to fill the window
(`position: fixed`, full width and height, no margin, no border), so the
top bar, name and facts are hidden behind it (D3). `Collapse`, `Fit` and the
zoom readout render inside the dialog only while it is open; `Expand` sits
outside it.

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
- **Back.** Expanding pushes no history entry, so Back leaves the asset page
  as it would when collapsed.
- **Unmounting.** Back, moving to another Asset and the end of the session
  all unmount `AssetPage`, which removes the open dialog. Nothing needs
  closing by hand.

Alternatives:

- *A second `<img>` in a separate dialog.* It would rely on the browser's
  cache, which `Cache-Control: no-store` rules out (D16).
- *A `position: fixed` layer plus `inert` on the rest.* The asset page does
  not own the top bar or `#root`, so it would need a context from `App` to
  mark them inert, and its own Escape and focus handling. The dialog gives
  all of this from the platform.
- *Hide the top bar by state from `App`.* It hides the bar, but not the
  focus order, and it spreads the viewer's state into `App`.
- *The Fullscreen API.* Out of scope (D3).

### 2. The image is an `<img>` sized in CSS pixels, not a canvas

While expanded, the asset page's `<img>` (decision 1) gets
`position: absolute`, and its `width`, `height`, `left` and `top` are set
inline from the view state. While collapsed, it has no inline size or
position, and the asset page's stylesheet sizes it as today.

- **Scale.** At a zoom `z` (1 means 100%), the image's CSS width is
  `naturalWidth × z ÷ devicePixelRatio` (D10). Its height follows the same
  rule.
- **Snapping.** `left` and `top` are rounded to whole device pixels
  (multiples of `1 ÷ devicePixelRatio` CSS pixels). Then at 100% each image
  pixel lands on exactly one device pixel, with no resampling. Rounding can
  move a point by less than one device pixel, so the spec's "centred" and
  "stays under the pointer" hold to within one device pixel; an image of
  100 pixels in a window of 101 sits 0 or 1 device pixel from the left.
- **Sharp pixels.** Above 100% the image gets `image-rendering: pixelated`,
  which draws each device pixel in the colour of the nearest image pixel.
  At a zoom between whole multiples, such as 141%, image pixels then cover
  blocks of uneven size, which the user accepted (D15); zoom steps are not
  snapped. At or below 100% it gets `image-rendering: auto`, so the browser
  smooths it (D9). A class on the image switches between the two.
- **No `transform: scale()` and no `will-change`.** A scaled, promoted layer
  is rasterized once and then stretched, which blurs at high zoom and can
  exceed GPU texture limits at 800%. Sizing the element lets the browser
  paint only the tiles in view.

Alternatives:

- *A `<canvas>` that draws the visible part.* It gives exact control of
  device pixels and smoothing. But it has no alt text without extra roles,
  needs its own redraw loop, and jsdom has no canvas, so the component tests
  could check only the maths. The `<img>` keeps the image's `alt` and lets
  the tests assert sizes directly.
- *A zoom library,* such as `react-zoom-pan-pinch`. Such libraries scale
  with CSS transforms in CSS pixels. They know nothing of device pixels or
  sharp pixels above 100%, so the spec's rules would be work around a
  library. OpenSeadragon needs a tile pyramid, which is out of scope. No
  dependency is added.

### 3. Zoom and pan maths live in a plain module

A new `web/src/viewerGeometry.ts` holds the view as
`{ zoom, x, y }`: the zoom (1 means 100%) and the image's top-left corner in
CSS pixels relative to the window. Its pure functions take the window size,
the image's natural size and the device pixel ratio:

- `fitZoom`: the largest zoom at which the whole image fits, capped at 1.
- `fitView`: fit, centred.
- `zoomAt(view, factor or target zoom, point)`: zooms so the image point
  under `point` stays under it, clamps the zoom to fit…8, then applies the
  pan limits.
- `panBy(view, dx, dy)`: moves, then applies the pan limits.
- `clampView`: on each axis, an image larger than the window keeps its edges
  at or beyond the window's edges; an image not larger is centred.

The component holds the view in `useState` and calls these functions from
its event handlers. The zoom text is `Math.round(zoom × 100)` followed by
`%`. A computed zoom within 1e-9 of a limit or of 1 is treated as equal to
it, so `√2 × √2` from 100% reads `200%` and reaches 800% exactly.

### 4. Input: native listeners where React's are passive

- **Wheel.** React attaches `wheel` listeners as passive, so they cannot stop
  the page from scrolling. The viewer adds a native, non-passive `wheel`
  listener on the dialog in an effect. Each event zooms by
  `exp(-deltaY × k)` around the pointer. `deltaMode` lines and pages are
  converted to pixels first. A wheel event with `ctrlKey` is a trackpad
  pinch in Chromium and Firefox, and uses a larger `k`. The exact `k` values
  are tuned by hand.
- **Drag and touch pinch.** Pointer events on the image area, with
  `setPointerCapture` and `touch-action: none`. One pointer pans by its
  movement. Two pointers zoom by the change in their distance, around
  their midpoint, and pan by the midpoint's movement.
- **Safari's trackpad pinch** sends `gesturestart` and `gesturechange`
  instead of wheel events. The viewer listens for them when they exist,
  calls `preventDefault()`, and zooms by the change in `scale` around the
  pointer.
- **Keys.** A `keydown` handler on the dialog: `+` and `=` zoom by √2 and
  `-` by 1/√2 around the window's centre; `0` fits; `1` sets zoom 1 around
  the centre; the arrow keys pan by one eighth of the window's width or
  height. Keys with Ctrl, Alt or Meta held are left to the browser, so
  browser zoom (Ctrl and `+`) still works. Escape is the dialog's `cancel`
  event (decision 1).
- **Double-click.** At fit, sets zoom 1 around the clicked point. At any
  other zoom, fits.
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
change, a view at fit stays at fit; any other view keeps its zoom, raised to
the new fit if needed, and is clamped again.

### 6. Expand shows only for an image that has loaded

`Picture` tracks three image states: loading, loaded and broken. The
`Expand` button shows only when loaded, because fit needs the image's
natural size (D13). The expanded viewer reads `naturalWidth` and
`naturalHeight` from the asset page's `<img>` through a ref.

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

None. Every choice here is client-side, inside one component, and cheap to
change later: no contract, stored data or dependency. Zooming one
full-resolution preview with no tile pyramid is epic #356's shared decision,
already recorded there.

## Risks / Trade-offs

- [jsdom has no `showModal()`, `inert` or layout, so unit tests cannot prove
  that the viewer covers the top bar or keeps Tab inside] → The tests stub
  `showModal()` and `close()` to set `open`, and assert the rest, including
  the Tab wrapping handler. The e2e journey proves covering
  (`document.elementFromPoint` at the top bar's position lands in the
  viewer), Tab and Shift+Tab containment and Escape in Chromium.
- [jsdom's default stylesheet, or a screen reader, may treat a closed
  `<dialog>` as hidden, so Testing Library's role queries and assistive
  technology might not find the collapsed image] → The first unit test of
  task 3.1 finds the collapsed image by its role and name. The e2e journey
  finds it by role in Chromium. If either fails, the build adjusts the closed dialog's
  markup or style so the image is exposed, keeps the one `<img>` node, and
  notes the choice in the Deviations Ledger. The spec's rule that the image is fetched once does
  not change.
- [A very large preview at 800% makes a very large `<img>` element, which
  may paint slowly] → The element is sized, not transformed, so only tiles
  in view are painted. The build tries a large image by hand, such as
  6,000 by 4,000 pixels, and notes the result in the task line. A canvas
  renderer stays possible later without a spec change.
- [Rounding to device pixels at a fractional ratio, such as 1.5, could still
  resample at 100%] → Positions snap to multiples of `1 ÷ ratio`, and the
  width is exactly `naturalWidth ÷ ratio` at 100%. The e2e journey runs at
  ratio 1.5 and compares every device pixel in a sampled region with the
  decoded image at 100%, 400% and 141%.
- [The preview is a JPEG, so its pixels differ from the uploaded pattern]
  → The e2e check compares with the decoded image, read from the viewer's
  own `<img>` on a canvas, not with the uploaded pattern. A flat region
  would pass any check, so the pattern is busy: neighbouring pixels differ
  clearly, and a blended pixel would match neither neighbour. The check
  allows a small colour tolerance for the screenshot's encoding, smaller
  than the difference between neighbours.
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

- The wheel and trackpad zoom rates (the `k` values in decision 4) are tuned
  by hand during the build. The spec fixes only the direction, the anchor
  point and the limits.

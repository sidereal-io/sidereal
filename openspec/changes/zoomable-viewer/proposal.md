<!-- Plain language: Lead with the problem and resulting behavior. Give a reader enough context to decide whether the scope solves that problem. Keep the required headings. -->

## Why

On the asset page, Nova sees the whole image at a size set by the window,
and cannot look closer. An astrophotographer needs to check detail, such as
focus and the shape of stars, at full resolution. Epic #356's exit
demonstration ends with Nova zooming into an image, and the full-resolution
preview it needs has landed (#526).

## What Changes

- **New: the image viewer.** On the asset page, Nova expands the image in
  place to fill the browser window, and collapses it again (D2, D3). Nova
  expands it with an Expand control or by clicking the image (D4). The
  address stays `/assets/<id>`, and the server does not change (D2).
- While expanded, Nova zooms and pans the Asset's one full-resolution
  preview, or its original when there is no preview (D1). It opens at fit,
  zooms from fit to 800%, and keeps the image on screen (D6). 100% means
  one image pixel per physical screen pixel (D10). Above 100% pixels show
  sharp, with no smoothing, also at zooms between whole multiples, where
  they cover blocks of uneven size (D9, D15).
- The viewer shows the image the asset page already loaded, and never
  requests it again (D16). The image routes keep `Cache-Control: no-store`.
- Nova zooms with the wheel, pinch, keys and double-click, and pans by
  dragging or with the arrow keys (D8). Only three controls float over the
  image: Collapse, Fit and the zoom percentage (D7). Every action works from
  the keyboard (D14).
- Zoom and pan are not kept: a reload shows the asset page collapsed (D5).
- An image that cannot display offers no Expand control (D13).
- **Changed: the asset page.** Its rule on what it shows (the image whole,
  the name and the facts) now holds while the image is collapsed (D17).
  DESIGN.md's Asset page section gains the `Expand` button.
- **New: an `### Image viewer` section in DESIGN.md**, chosen from HTML
  drafts and drawn in Penpot before the build (D11). It may add tokens.
- The screen is called "image viewer" in specs and code. The glossary does
  not change (D12).

## Capabilities

### New Capabilities

- `image-viewer`: how Nova expands the asset page's image to fill the
  window, zooms and pans it, and collapses it; the zoom range and the
  meaning of 100%; the floating controls, keys and pointer gestures;
  keyboard access; and its look from DESIGN.md.

### Modified Capabilities

- `asset-page`: "The asset page shows the image, its name and its facts"
  now applies while the image is collapsed; while it is expanded,
  `image-viewer` says what shows (D17). An image that cannot display still
  keeps its name and facts. The `Expand` control and what it does belong to
  `image-viewer`.

## Impact

- **Web (`web/`):** `web/src/AssetPage.tsx` and `AssetPage.css` gain the
  Expand control and the expanded state. A new image viewer component and
  stylesheet hold zoom, pan, the controls and keys. The top bar in
  `web/src/Bar.tsx` must hide while the image is expanded. New unit tests
  sit beside them, and the browser journey gains a zoom step.
- **Design:** `DESIGN.md` gains an `### Image viewer` section, its
  `### Asset page` section gains the `Expand` button, and
  `web/src/styles/tokens.css` is regenerated if that section adds tokens.
  The Penpot file gains a page named `Options: image-viewer`.
- **Server, API, database:** no change.
- **Dependencies:** none planned. Zoom and pan are built on browser APIs.

<!-- Plain language: Write questions and answers so a reader without the conversation can understand each decision and its source. Keep the confirmation marker exactly as written. -->

## Story

#528 zoomable-viewer — Nova opens an image in a viewer and pans and zooms it,
https://github.com/sidereal-io/sidereal/issues/528

## Decisions

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | What image does the image viewer zoom? | The Asset's one full-resolution preview, the same image the asset page shows (the original when there is no preview). No tile pyramid. | Evidence: #356 shared decision 5; `openspec/specs/image-preview` (the preview keeps the image's width and height) |
| D2 | Where does the image viewer live? | Inside the asset page, with no address of its own and no server change. The image area shows the preview; Nova expands it in place to fill the window and collapses it back. The address stays `/assets/<id>`. v0.x's Expand behaviour is an example of intent only: none of its code or technical choices are reused. | User |
| D3 | What does "full-screen" mean? | Expanded, the image fills the browser window in place: the top bar and the asset page's name and facts are hidden, and controls float over the image (DESIGN.md's gallery family). The browser's own fullscreen mode is out of scope. | User |
| D4 | How does Nova expand the image? | With an Expand control on the asset page, or by clicking the image. On the asset page the image shows at fit and cannot be zoomed or panned; zoom and pan work only while expanded. | User |
| D5 | Is zoom or pan kept in the address or across a reload? | No. A reload shows the asset page collapsed, and the next expand opens at fit. | User |
| D6 | What zoom range does the image viewer allow? | It opens at fit: the whole image visible, never enlarged beyond 1:1. Nova zooms out only as far as fit and in up to 800%. Panning stops before the image leaves the screen; an image smaller than the window stays centred. | User |
| D7 | Which floating controls does the expanded image viewer show? | Only three: Collapse, Fit, and the current zoom as a percentage in the mono face. No zoom-in, zoom-out or 1:1 buttons. | User |
| D8 | How else does Nova zoom, pan and leave? | Keys: `+` and `-` zoom, `0` fits, `1` shows 1:1, arrow keys pan, Escape collapses. Wheel and pinch zoom around the pointer; keys zoom around the centre. Dragging pans. Double-click switches between fit and 1:1 at the clicked point. | User |
| D9 | How are image pixels drawn when zoomed? | Sharp squares above 1:1, smoothed at and below it. | User |
| D10 | What does 100% (1:1) mean? | One image pixel per physical device pixel, as in PixInsight or Photoshop, whatever the display scaling or browser zoom. Not one image pixel per CSS pixel. | User |
| D11 | How is the image viewer's look chosen? | HTML drafts first; the user picks one; then it goes into Penpot and a new section in DESIGN.md before the build, as the asset page did. | User |
| D12 | What is the screen called, given the glossary's `viewer` role? | "Image viewer" everywhere in specs and code, with no glossary entry; screen names live in DESIGN.md. | User |
| D13 | What happens when the image cannot display? | The asset page keeps its current message and offers no Expand control; clicking the message does nothing. | Assumption |
| D14 | Can Nova reach every action without a pointer? | Yes. Expand, Collapse and Fit are keyboard-focusable buttons; the zoom percentage is text, not a tab stop. Keys work while expanded; after collapse, focus returns to the Expand control. | Assumption |
| D15 | How are image pixels drawn at a zoom between whole multiples of 100%, such as about 141% after one `+` from 100%? | Sharp, with no smoothing, even though image pixels then cover blocks of uneven size (1 or 2 screen pixels at 141%), as in PixInsight and Photoshop. The wheel and `+` keep their smooth steps; zoom does not snap to whole multiples. The tests compare the screen with the decoded image at 100%, 400% and one in-between zoom, at a device pixel ratio of 1.5. | User |
| D16 | How does the expanded viewer get its image, given that the image routes send `Cache-Control: no-store`? | The image is never fetched twice. The viewer shows the one `<img>` the asset page already loaded; the suggested means is to put that image inside a `<dialog>` that CSS shows in the page while closed, and call `showModal()` to expand. A browser test blocks the image route after the first load. `Cache-Control: no-store` stays: it is a deliberate privacy rule of the asset-library spec. | User |
| D17 | Does this change also change the asset page's own rules and its DESIGN.md section? | Yes. An `asset-page` delta limits what the page shows to the collapsed state, and DESIGN.md's Asset page section gains the `Expand` button. | User |
| D18 | How does the plan make sure pixels stay sharp at every zoom, given that CSS `image-rendering: pixelated` may still blend at an in-between zoom such as 141%? | OpenSeadragon renders the expanded image for now, with image smoothing turned off above 100% (its `imageSmoothingEnabled`, on the canvas drawer), so pixels stay sharp at every zoom. Every zoom level stays; nothing snaps to fixed steps. OpenSeadragon gets the image the asset page already loaded, for example through a custom tile source, and never fetches the preview again (D16). A later switch to another renderer, such as our own canvas 2D drawing, is acceptable if OpenSeadragon proves wrong. If OpenSeadragon cannot avoid a second fetch or cannot meet D7 to D10, the build stops and asks the user. The browser comparison with the decoded image stays the proof of sharpness. | User |
| D19 | Does zooming in crop the image, against the asset page's rule that the image is not cropped? | No. Parts of a zoomed image outside the window are only out of view, not cut off; panning brings them into view. The asset page's rules say this for the expanded state, and the facts are hidden only while expanded. | User |
| D20 | OpenSeadragon, as first planned, stretches each tile by one CSS pixel, merges tile edges above 110%, keeps a stale pixel ratio, and ignores Safari's trackpad pinch. Which renderer? | Keep OpenSeadragon, with workarounds: tiles are not stretched (an override of the overlap rule, or the WebGL drawer), tile-edge merging is off (`smoothTileEdgesMinZoom`), OpenSeadragon's stored pixel ratio is set by hand whenever the device pixel ratio changes, and our own handler zooms on Safari's trackpad pinch. Each reliance on OpenSeadragon internals is a follow-up issue: #561 (tile stretching and edge merging), #562 (stale pixel ratio), #563 (Safari pinch). If a workaround breaks, pivot to our own canvas 2D renderer. The one-fetch rule, D10 and D15 stay, and the browser pixel comparison samples across a tile edge. | User |
| D21 | Plan review round 4 found that a resize can overwrite the zoom, that the wheel's pan limit and the smoothing switch run after the frame is drawn, that the image can blank on expand, that Shift+Tab can leave the viewer from OpenSeadragon's canvas, and that no test checks an odd window width or a pinch. How is each fixed? | Fix all six as the reviewer says. Apply the zoom and pan limits, and the smoothing switch, on OpenSeadragon's pre-draw `viewport-change` event, and set the view again after OpenSeadragon's own resize step. Keep the image showing until the viewer's first frame is drawn. Keep OpenSeadragon's canvas from taking focus. Add a browser pixel check at an odd window width and a touch-pinch browser check. | User |
| D22 | The e2e runner has only Chromium, so no automated test can send a Safari trackpad pinch. How is the Safari pinch scenario verified? | Add Playwright's WebKit browser to the e2e runner and run the Safari pinch check there. WebKit on Linux may not deliver real `gesturestart` and `gesturechange` events from a trackpad; if the check can only send synthetic gesture events, its evidence says so, and #563 stays open for a check on real Safari. | User |

## Changes from the story

- **Cut: a separate viewer screen.** The story's "viewer screen reached from the
  asset page" becomes an expanded state of the asset page's own image, with no
  address and no server change (D2). The "way back" is Collapse or Escape.
- **Cut: zoom-in and zoom-out buttons.** The story listed zoom buttons; only
  Collapse and Fit are buttons, and the zoom readout beside them is text (D7). Wheel, pinch, keys and
  double-click cover the rest (D8).
- **Added: device-pixel 1:1 and sharp pixels above 1:1** (D9, D10, D15).
- **Added: OpenSeadragon as the expanded image's renderer** (D18), the
  change's one new dependency.
- **Added: the asset page's own rules and DESIGN.md section change for the
  `Expand` button** (D17).
- **Added: HTML drafts, Penpot and a DESIGN.md section before the build** (D11).

Confirmed by user: yes

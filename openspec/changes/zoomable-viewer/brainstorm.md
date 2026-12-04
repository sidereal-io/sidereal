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
| D14 | Can Nova reach every action without a pointer? | Yes. Expand and the floating controls are keyboard-focusable buttons; keys work while expanded; after collapse, focus returns to the Expand control. | Assumption |

## Changes from the story

- **Cut: a separate viewer screen.** The story's "viewer screen reached from the
  asset page" becomes an expanded state of the asset page's own image, with no
  address and no server change (D2). The "way back" is Collapse or Escape.
- **Cut: zoom-in and zoom-out buttons.** The story listed zoom buttons; only
  Collapse, Fit and the zoom readout are buttons (D7). Wheel, pinch, keys and
  double-click cover the rest (D8).
- **Added: device-pixel 1:1 and sharp pixels above 1:1** (D9, D10).
- **Added: HTML drafts, Penpot and a DESIGN.md section before the build** (D11).

Confirmed by user: yes

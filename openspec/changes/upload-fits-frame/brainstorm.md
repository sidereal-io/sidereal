<!-- Plain language: Write questions and answers so a reader without the conversation can understand each decision and its source. Keep the confirmation marker exactly as written. -->

## Story

#600 upload-fits-frame — Nova uploads a FITS frame and finds it in the library, named as FITS, with its file size ⭐ walking skeleton.
https://github.com/sidereal-io/sidereal/issues/600

## Decisions

| # | Question | Answer | Source |
|---|---|---|---|
| D1 | Which Source does an upload use? | Each registered Source in registration order; a refusal passes the file to the next; the first that proposes an Asset wins. | Evidence: #600 packet, Scope |
| D2 | How does `astro.fits` recognise a FITS file? | By its leading bytes only: the first header card is `SIMPLE  =` with the logical value `T`. No other header value is read. | Evidence: #600 packet, Scope |
| D3 | What media type does a FITS frame get? | `image/fits`. | Evidence: #600 packet, Scope; #357 Shared decisions |
| D4 | What does the asset page's `Format` line say for `image/fits`? | `FITS`. | Evidence: #600 packet, Scope; `web/src/AssetPage.tsx` format map |
| D5 | What stays out of this story? | Any header value beyond recognition, making a preview, XISF, camera raw, compressed FITS handling. | Evidence: #600 packet, Scope (out) |
| D6 | Where do Format and File size show? | On the asset page only. The library card shows the frame by its name, with the no-preview placeholder. | Assumption |
| D7 | Which assets show the placeholder instead of loading the original? | Only an asset with no preview whose original the browser cannot display, such as FITS. It shows the text `No preview yet.` in the picture's place, on the library card and the asset page. A PNG or JPEG still shows its original until its preview arrives, as it does today. | Assumption |
| D8 | What reason does Nova see when no Source recognises a file, such as a GIF? | One sentence that names every format any Source accepts: `only PNG, JPEG, TIFF and FITS files are supported`. The design says how the server builds it from the Sources; that may change `plugin-abi`. | Assumption |
| D9 | Is `Processing: Done` beside `No preview yet.` acceptable for a frame? | Yes. Done is accurate for the work this story asks for; later #357 stories add the header and preview Operators to the same goal. | Assumption |
| D10 | Where does the first sample FITS file come from? | A tiny synthetic frame, such as 8 by 8 pixels at 16 bits, a few KiB, committed with a README that says exactly how it was made. | Assumption |
| D11 | What does "frame" mean? | One FITS image file as the camera or a stacking program wrote it. Added to `openspec/glossary.md` (Assets and processing); this story's specs use the term. | User |
| D12 | Does a TIFF with no preview also show the placeholder? | No. Only `image/fits` shows `No preview yet.` A TIFF keeps today's specified behaviour: it loads its original and falls back to `This image could not be displayed.` A later fix can bring TIFF in. | Assumption |
| D13 | How does the library card learn that an Asset is a FITS frame? (Asked in the plan step, after the ledger was confirmed.) | Add `media_type` to the list entry, so the list, the upload answer and every Asset message carry it. This reverses the asset-library rule that a list entry and the upload response hold no `media_type`; that rule's reason, that nothing else needed the media type, no longer holds. | Assumption |
| D14 | Which Operator records a frame's file size, and under which facet? (Asked in the plan step, after the ledger was confirmed; revised after the round 1 plan review.) | A new astro pack Operator that accepts `image/fits` and writes the image pack's existing facet `image.file-size`. ADR-008 asks for one shared facet name per fact, which any granted Operator may write; ADR-019 asks the pack that adds a format to add its own Operator, so the image pack stays unaware of FITS. The `processed` goal runs it after the image pack's file-size Operator. The astro pack's own tests run the Operator through the plugin-abi Registry and need no `image.file-size` schema; the server's tests show core storing the value. (Revised after the round 2 plan review.) | Assumption |

## Changes from the story

- **Cut:** the packet's scope says the asset page *and library* show the format and file size. Only the asset page shows them (D6). Adding them to library cards changes every card, for every format, so it belongs to a card redesign in another story. No issue is filed for it yet.
- **Added:** the glossary term "frame" (D11), committed on this branch as its own `docs:` commit.

Confirmed by user: yes

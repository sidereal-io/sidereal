/*
 * The image viewer: the asset page's image, expanded to fill the window in
 * a modal `<dialog>`, where the renderer draws it from the page's own
 * `<img>`, with no second request (design decision 1). The `<img>` stays in
 * the page behind the dialog, with its node and `src` unchanged.
 */
import { useLayoutEffect, useRef, useState } from "react";
import {
  createRenderer,
  type Renderer,
  type RendererEvent,
} from "./imageViewerRenderer.ts";
import { fitZoom, placement, zoomText, type Size } from "./viewerGeometry.ts";
import "./ImageViewer.css";

function windowSize(): Size {
  return { width: window.innerWidth, height: window.innerHeight };
}

function deviceRatio(): number {
  return window.devicePixelRatio || 1;
}

function naturalSize(image: HTMLImageElement): Size {
  return { width: image.naturalWidth, height: image.naturalHeight };
}

// Sizes the placeholder to the window in device pixels and draws the
// decoded image on it at fit, where the renderer will draw it: smoothed at
// high quality below 100%, and not smoothed at 100%, so the hand-over to the
// renderer changes no pixel (brainstorm D9, D21).
function drawPlaceholder(canvas: HTMLCanvasElement, image: HTMLImageElement) {
  const window = windowSize();
  const ratio = deviceRatio();
  const size = naturalSize(image);
  const fit = fitZoom(window, size, ratio);
  // Setting the size clears the canvas and resets its context.
  canvas.width = Math.round(window.width * ratio);
  canvas.height = Math.round(window.height * ratio);
  const context = canvas.getContext("2d");
  if (!context) return;
  context.imageSmoothingEnabled = fit < 1;
  context.imageSmoothingQuality = "high";
  const at = placement(
    { x: size.width / 2, y: size.height / 2 },
    fit,
    window,
    size,
    ratio,
  );
  context.drawImage(image, at.x, at.y, at.width, at.height);
}

export interface ImageViewerProps {
  // The asset page's own `<img>`, loaded and decoded.
  image: HTMLImageElement;
  // Whether the image is expanded. Render a new viewer (a new `key`) for
  // each expand, so each opens at fit.
  open: boolean;
  // Called to collapse: the caller sets `open` to false.
  onCollapse: () => void;
}

// The expanded image and its controls. While `open`, the dialog fills the
// window over the whole page; closed, it shows nothing.
function ImageViewer({ image, open, onCollapse }: ImageViewerProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const stageRef = useRef<HTMLDivElement>(null);
  const placeholderRef = useRef<HTMLCanvasElement>(null);
  const collapseRef = useRef<HTMLButtonElement>(null);
  const fitRef = useRef<HTMLButtonElement>(null);
  const retryRef = useRef<HTMLButtonElement>(null);
  const rendererRef = useRef<Renderer | null>(null);
  // The last frame the renderer drew, or null before its first.
  const [frame, setFrame] = useState<{ zoom: number } | null>(null);
  // Whether the renderer has drawn a complete frame, so the placeholder
  // can go.
  const [ready, setReady] = useState(false);

  useLayoutEffect(() => {
    const dialog = dialogRef.current;
    const stage = stageRef.current;
    const placeholder = placeholderRef.current;
    if (!open || !dialog || !stage || !placeholder) return;

    function onResize() {
      if (placeholder) drawPlaceholder(placeholder, image);
    }

    // The placeholder shows the image from the first frame the dialog is
    // painted, before the renderer has drawn (D21).
    drawPlaceholder(placeholder, image);
    dialog.showModal();
    collapseRef.current?.focus();

    function onChange(event: RendererEvent) {
      if (event.type === "frame") {
        setFrame({ zoom: event.zoom });
      } else if (event.type === "ready") {
        window.removeEventListener("resize", onResize);
        setReady(true);
      }
    }
    const renderer = createRenderer(stage, image, onChange);
    rendererRef.current = renderer;
    window.addEventListener("resize", onResize);

    // Escape raises `cancel`: collapse through the same path as `Collapse`.
    // Some browsers close a modal dialog on a repeated Escape without a
    // cancelable `cancel`, so a `close` collapses too.
    function onCancel(event: Event) {
      event.preventDefault();
      onCollapse();
    }
    function onClose() {
      if (dialog && !dialog.open) onCollapse();
    }
    dialog.addEventListener("cancel", onCancel);
    dialog.addEventListener("close", onClose);

    // The viewer's buttons, in Tab order: `Collapse`, `Fit`, and `Retry`
    // while it shows.
    function stops(): HTMLButtonElement[] {
      return [collapseRef.current, fitRef.current, retryRef.current].filter(
        (button) => button !== null,
      );
    }
    // A modal dialog makes the page inert, but Tab from its last button can
    // still reach the browser's own controls, so the viewer moves focus
    // itself. On `document`, in the capture phase, it sees every key, even
    // when a click has left focus on the body.
    function onKeyDown(event: KeyboardEvent) {
      if (event.key !== "Tab") return;
      event.preventDefault();
      const list = stops();
      if (list.length === 0) return;
      const at = list.indexOf(document.activeElement as HTMLButtonElement);
      const step = event.shiftKey ? -1 : 1;
      const next =
        at < 0
          ? event.shiftKey
            ? list[list.length - 1]
            : list[0]
          : list[(at + step + list.length) % list.length];
      next.focus();
    }
    // Focus never rests on anything else in the dialog, such as the
    // renderer's container.
    function onFocusIn(event: FocusEvent) {
      if (!stops().includes(event.target as HTMLButtonElement)) {
        collapseRef.current?.focus();
      }
    }
    document.addEventListener("keydown", onKeyDown, true);
    dialog.addEventListener("focusin", onFocusIn);

    return () => {
      document.removeEventListener("keydown", onKeyDown, true);
      dialog.removeEventListener("focusin", onFocusIn);
      dialog.removeEventListener("cancel", onCancel);
      dialog.removeEventListener("close", onClose);
      window.removeEventListener("resize", onResize);
      rendererRef.current = null;
      renderer.destroy();
      if (dialog.open) dialog.close();
    };
  }, [open, image, onCollapse]);

  const zoom =
    frame?.zoom ?? fitZoom(windowSize(), naturalSize(image), deviceRatio());

  return (
    <dialog className="image-viewer" ref={dialogRef} aria-label={image.alt}>
      <div className="image-viewer-stage" ref={stageRef} />
      {!ready && (
        <canvas
          className="image-viewer-placeholder"
          ref={placeholderRef}
          data-testid="image-viewer-placeholder"
        />
      )}
      <div className="viewer-bar viewer-top-right">
        <button
          className="button-compact"
          type="button"
          ref={fitRef}
          onClick={() => rendererRef.current?.fit()}
        >
          Fit
        </button>
        <button
          className="button-compact"
          type="button"
          ref={collapseRef}
          onClick={onCollapse}
        >
          Collapse
        </button>
      </div>
      {open && (
        <p className="viewer-bar viewer-text viewer-bottom-left">
          <span className="viewer-zoom">{zoomText(zoom)}</span>
        </p>
      )}
    </dialog>
  );
}

export default ImageViewer;

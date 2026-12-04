/*
 * The image viewer: the asset page's image, expanded to fill the window in
 * a modal `<dialog>`, where the renderer draws it from the page's own
 * `<img>`, with no second request (design decision 1). The `<img>` stays in
 * the page behind the dialog, with its node and `src` unchanged.
 */
import { useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import {
  createRenderer,
  type Renderer,
  type RendererEvent,
} from "./imageViewerRenderer.ts";
import { zoomOnSafariPinch } from "./safariPinch.ts";
import {
  fitZoom,
  placement,
  zoomText,
  type Point,
  type Size,
} from "./viewerGeometry.ts";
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

// Where the placeholder draws the decoded image: where the renderer draws
// it, at fit, centred, unless `view` gives the renderer's view. At fit it is
// smoothed at high quality below 100%, and not smoothed at 100%, so the
// hand-over to the renderer changes no pixel (brainstorm D9, D21). Away from
// fit it is smoothed, as the renderer draws a view that full resolution has
// not covered yet. `key` tells one drawing from another.
function placeholderDrawing(
  image: HTMLImageElement,
  view?: { zoom: number; centre: Point },
) {
  const window = windowSize();
  const ratio = deviceRatio();
  const size = naturalSize(image);
  const fit = fitZoom(window, size, ratio);
  const zoom = view?.zoom ?? fit;
  const atFit = Math.abs(zoom - fit) <= tolerance;
  const centre =
    view && !atFit ? view.centre : { x: size.width / 2, y: size.height / 2 };
  const width = Math.round(window.width * ratio);
  const height = Math.round(window.height * ratio);
  const at = placement(centre, zoom, window, size, ratio);
  return {
    width,
    height,
    at,
    smoothing: atFit ? fit < 1 : true,
    key: JSON.stringify([width, height, at]),
  };
}

// Sizes the placeholder to the window in device pixels and draws the
// decoded image on it as `placeholderDrawing` says.
function drawPlaceholder(
  canvas: HTMLCanvasElement,
  image: HTMLImageElement,
  drawing: ReturnType<typeof placeholderDrawing>,
) {
  // Setting the size clears the canvas and resets its context.
  canvas.width = drawing.width;
  canvas.height = drawing.height;
  const context = canvas.getContext("2d");
  if (!context) return;
  context.imageSmoothingEnabled = drawing.smoothing;
  context.imageSmoothingQuality = "high";
  const { at } = drawing;
  context.drawImage(image, at.x, at.y, at.width, at.height);
}

// How long full resolution may take to cover the view before the viewer
// shows its error (brainstorm D24).
const fullResolutionWait = 5000;

// A zoom this close to fit counts as fit.
const tolerance = 1e-9;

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
  // `Retry`'s action, which restarts the viewer's timer.
  const retryActionRef = useRef<(() => void) | null>(null);
  // The last frame the renderer drew, or null before its first.
  const [frame, setFrame] = useState<{
    zoom: number;
    complete: boolean;
  } | null>(null);
  // Whether the renderer has drawn a complete frame, so the placeholder
  // can go.
  const [ready, setReady] = useState(false);
  // Whether full resolution has not covered the view in time.
  const [failed, setFailed] = useState(false);

  useLayoutEffect(() => {
    const dialog = dialogRef.current;
    const stage = stageRef.current;
    const placeholder = placeholderRef.current;
    if (!open || !dialog || !stage || !placeholder) return;

    // The placeholder shows the image from the first frame the dialog is
    // painted, before the renderer has drawn (D21). `placeholderKey` is
    // its drawing now, so an unchanged drawing is skipped.
    let placeholderKey = "";
    function showPlaceholder(view?: { zoom: number; centre: Point }) {
      if (!placeholder) return;
      const drawing = placeholderDrawing(image, view);
      if (drawing.key === placeholderKey) return;
      placeholderKey = drawing.key;
      drawPlaceholder(placeholder, image, drawing);
    }
    showPlaceholder();
    dialog.showModal();
    collapseRef.current?.focus();

    // The viewer's timer (design decision 2, "Full resolution that does
    // not arrive"): one from the press of `Expand` until `ready`, and one
    // while frames at 100% or above are not complete.
    let isReady = false;
    let openingTimer: number | undefined;
    let fullTimer: number | undefined;
    function startOpeningTimer() {
      window.clearTimeout(openingTimer);
      openingTimer = window.setTimeout(() => {
        setFailed(true);
      }, fullResolutionWait);
    }
    function startFullTimer() {
      window.clearTimeout(fullTimer);
      fullTimer = window.setTimeout(() => {
        fullTimer = undefined;
        setFailed(true);
      }, fullResolutionWait);
    }
    function stopFullTimer() {
      window.clearTimeout(fullTimer);
      fullTimer = undefined;
    }
    startOpeningTimer();

    function onChange(event: RendererEvent) {
      if (event.type === "frame") {
        // Until `ready`, the placeholder shows the renderer's view, so the
        // keys, the wheel and a drag still show their effect if opening
        // does not finish. It is drawn again only when the view changed.
        if (!isReady) {
          showPlaceholder({ zoom: event.zoom, centre: event.centre });
        }
        // Each drawn frame, for the browser journey to read as it is drawn.
        if (dialog) {
          dialog.dataset.zoom = String(event.zoom);
          dialog.dataset.centre = `${String(event.centre.x)},${String(event.centre.y)}`;
          dialog.dataset.smoothing = String(event.smoothing);
          dialog.dataset.complete = String(event.complete);
        }
        // The zoom level and the loading indicator change in the frame the
        // renderer has just drawn, before it is painted, not a task later.
        // eslint-disable-next-line @eslint-react/dom-no-flush-sync -- each drawn frame must show its own indicator (spec "Full resolution loads under an indicator")
        flushSync(() => {
          setFrame({ zoom: event.zoom, complete: event.complete });
          // Full resolution, or the level that fits, covers the view: there
          // is nothing left to report.
          if (event.complete) setFailed(false);
        });
        if (event.zoom >= 1 && !event.complete) {
          if (fullTimer === undefined) startFullTimer();
        } else {
          stopFullTimer();
        }
      } else if (event.type === "ready") {
        isReady = true;
        window.clearTimeout(openingTimer);
        setReady(true);
      } else {
        // A double-click: from fit to 100% at its point, else back to fit.
        const view = renderer.view();
        if (Math.abs(view.zoom - view.fit) <= tolerance) {
          renderer.zoomTo(1, event.at);
        } else {
          renderer.fit();
        }
      }
    }
    const renderer = createRenderer(stage, image, onChange);
    rendererRef.current = renderer;
    const stopPinch = zoomOnSafariPinch(stage, renderer);

    // A new window size or device pixel ratio sets a new fit (design
    // decision 5). A view at fit stays at fit; any other keeps its zoom,
    // which the renderer raises to the new fit if needed. While the
    // placeholder shows, it is drawn again at the new fit in the same task,
    // before the next frame is painted (D24).
    function onResize() {
      if (!isReady) showPlaceholder();
      const view = renderer.view();
      renderer.resize(
        Math.abs(view.zoom - view.fit) <= tolerance
          ? "fit"
          : { zoom: view.zoom },
      );
    }
    window.addEventListener("resize", onResize);

    // Moving the window to a display with another ratio may fire no
    // `resize`, so the viewer also watches the ratio itself, and watches
    // again for the new ratio after each change. jsdom has no `matchMedia`.
    let ratioQuery: MediaQueryList | null = null;
    function watchRatio() {
      ratioQuery?.removeEventListener("change", onRatioChange);
      ratioQuery = null;
      if (typeof window.matchMedia !== "function") return;
      ratioQuery = window.matchMedia(
        `(resolution: ${String(deviceRatio())}dppx)`,
      );
      ratioQuery.addEventListener("change", onRatioChange);
    }
    function onRatioChange() {
      watchRatio();
      onResize();
    }
    watchRatio();

    retryActionRef.current = () => {
      setFailed(false);
      renderer.retry();
      if (isReady) startFullTimer();
      else startOpeningTimer();
    };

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
      // Browser zoom (Ctrl and `+`) and the browser's own shortcuts stay
      // the browser's.
      if (event.ctrlKey || event.altKey || event.metaKey) return;
      if (event.key !== "Tab") {
        if (act(event.key)) event.preventDefault();
        return;
      }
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
    // The keys of the image viewer: zoom by √2 around the window's centre,
    // fit, 100%, and pan by an eighth of the window.
    function act(key: string): boolean {
      const across = window.innerWidth / 8;
      const down = window.innerHeight / 8;
      switch (key) {
        case "+":
        case "=":
          renderer.zoomBy(Math.SQRT2);
          return true;
        case "-":
          renderer.zoomBy(Math.SQRT1_2);
          return true;
        case "0":
          renderer.fit();
          return true;
        case "1":
          renderer.zoomTo(1);
          return true;
        case "ArrowLeft":
          renderer.panBy(-across, 0);
          return true;
        case "ArrowRight":
          renderer.panBy(across, 0);
          return true;
        case "ArrowUp":
          renderer.panBy(0, -down);
          return true;
        case "ArrowDown":
          renderer.panBy(0, down);
          return true;
        default:
          return false;
      }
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

    // The renderer takes the wheel over the image. Over the controls, the
    // wheel would scroll the page behind the dialog, so the viewer stops it.
    function onWheel(event: WheelEvent) {
      event.preventDefault();
    }
    dialog.addEventListener("wheel", onWheel, { passive: false });

    return () => {
      window.clearTimeout(openingTimer);
      window.clearTimeout(fullTimer);
      retryActionRef.current = null;
      stopPinch();
      ratioQuery?.removeEventListener("change", onRatioChange);
      document.removeEventListener("keydown", onKeyDown, true);
      dialog.removeEventListener("focusin", onFocusIn);
      dialog.removeEventListener("wheel", onWheel);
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
  // Full resolution is still loading where the view needs it.
  const loading = frame !== null && frame.zoom >= 1 && !frame.complete;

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
          className="button-quiet button-compact"
          type="button"
          ref={fitRef}
          onClick={() => rendererRef.current?.fit()}
        >
          Fit
        </button>
        <button
          className="button-quiet button-compact"
          type="button"
          ref={collapseRef}
          onClick={onCollapse}
        >
          Collapse
        </button>
      </div>
      {open && (
        <p className="viewer-bar viewer-text viewer-bottom-left">
          <span className="viewer-zoom">
            {zoomText(zoom)}
            {loading && " · loading…"}
          </span>
        </p>
      )}
      {failed && (
        <div className="viewer-bar viewer-bottom-centre" role="alert">
          <p className="viewer-message">
            This image could not be shown at full resolution.
          </p>
          <button
            className="button-quiet button-compact"
            type="button"
            ref={retryRef}
            onClick={() => retryActionRef.current?.()}
          >
            Retry
          </button>
        </div>
      )}
    </dialog>
  );
}

export default ImageViewer;

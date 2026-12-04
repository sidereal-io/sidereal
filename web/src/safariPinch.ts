/*
 * Safari sends a trackpad pinch as its own `gesturestart`, `gesturechange`
 * and `gestureend` events, not as a wheel event with `ctrlKey`. OpenSeadragon
 * only cancels them, so without this the pinch would zoom neither the page
 * nor the image. These events are not standard, and only Safari sends them
 * (issue #563).
 */
import type { Point } from "./viewerGeometry.ts";

// What the pinch needs from the renderer.
export interface Zoomable {
  view(): { zoom: number };
  // Sets the zoom around a point in the window, in CSS pixels, at once.
  zoomTo(zoom: number, at?: Point): void;
}

// The fields of Safari's `GestureEvent` that the pinch reads.
interface GestureFields {
  scale?: number;
  clientX?: number;
  clientY?: number;
}

// Zooms on Safari's trackpad pinch over `container`, around the pinch's
// point. Returns a function that removes the listeners.
export function zoomOnSafariPinch(
  container: HTMLElement,
  renderer: Zoomable,
): () => void {
  let startZoom = renderer.view().zoom;

  function start(event: Event): void {
    event.preventDefault();
    startZoom = renderer.view().zoom;
  }

  function change(event: Event): void {
    event.preventDefault();
    const { scale, clientX, clientY } = event as Event & GestureFields;
    if (typeof scale !== "number" || !Number.isFinite(scale)) return;
    const at =
      typeof clientX === "number" && typeof clientY === "number"
        ? { x: clientX, y: clientY }
        : undefined;
    renderer.zoomTo(startZoom * scale, at);
  }

  function end(event: Event): void {
    event.preventDefault();
  }

  container.addEventListener("gesturestart", start);
  container.addEventListener("gesturechange", change);
  container.addEventListener("gestureend", end);
  return () => {
    container.removeEventListener("gesturestart", start);
    container.removeEventListener("gesturechange", change);
    container.removeEventListener("gestureend", end);
  };
}

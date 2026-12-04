/*
 * The image viewer's zoom and pan rules, as plain functions with no React,
 * DOM or renderer. A zoom `z` counts device pixels per image pixel, so a
 * zoom of 1 (100%) shows one image pixel on one physical screen pixel,
 * whatever the device pixel ratio. Window sizes are in CSS pixels; image
 * sizes and image points are in image pixels.
 */

export interface Size {
  width: number;
  height: number;
}

export interface Point {
  x: number;
  y: number;
}

// Where the image lies in the window, in device pixels from the window's
// top-left corner.
export interface Placement {
  x: number;
  y: number;
  width: number;
  height: number;
}

// The highest zoom: 800%.
export const maxZoom = 8;

// One zoom step: two steps double the zoom.
const step = Math.SQRT2;

// A computed zoom this close to a limit, or to a whole multiple of 100%,
// counts as that value, so two steps from 100% are exactly 200% and steps
// stop at exactly 800%.
const tolerance = 1e-9;

function snap(z: number, fit: number): number {
  if (Math.abs(z - fit) <= tolerance) return fit;
  const whole = Math.round(z);
  if (whole >= 1 && whole <= maxZoom && Math.abs(z - whole) <= tolerance) {
    return whole;
  }
  return z;
}

// The largest zoom at which the whole image shows in the window, capped at
// 1, so an image smaller than the window is never enlarged at fit.
export function fitZoom(window: Size, image: Size, ratio: number): number {
  const across = (window.width * ratio) / image.width;
  const down = (window.height * ratio) / image.height;
  return Math.min(across, down, 1);
}

// The zoom limited to fit…800%.
export function clampZoom(z: number, fit: number): number {
  const snapped = snap(z, fit);
  if (snapped < fit) return fit;
  if (snapped > maxZoom) return maxZoom;
  return snapped;
}

// One step in (1) or out (-1): the zoom times or divided by √2, clamped.
export function stepZoom(z: number, direction: 1 | -1, fit: number): number {
  return clampZoom(direction === 1 ? z * step : z / step, fit);
}

// CSS pixels per image pixel at a zoom.
export function cssScale(z: number, ratio: number): number {
  return z / ratio;
}

// Whether the zoomed image fits the window along one axis, with no part of
// it out of view.
export function fitsAxis(
  imageLength: number,
  z: number,
  windowLength: number,
  ratio: number,
): boolean {
  return imageLength * cssScale(z, ratio) <= windowLength + tolerance;
}

function clampAxis(
  centre: number,
  z: number,
  windowLength: number,
  imageLength: number,
  ratio: number,
): number {
  if (fitsAxis(imageLength, z, windowLength, ratio)) return imageLength / 2;
  // Half the window, in image pixels.
  const half = windowLength / cssScale(z, ratio) / 2;
  return Math.min(Math.max(centre, half), imageLength - half);
}

// The image point to show at the window's centre, limited on each axis so
// the image's edge stops exactly at the window's edge, or set to the
// image's middle on an axis where the zoomed image fits.
export function clampCentre(
  centre: Point,
  z: number,
  window: Size,
  image: Size,
  ratio: number,
): Point {
  return {
    x: clampAxis(centre.x, z, window.width, image.width, ratio),
    y: clampAxis(centre.y, z, window.height, image.height, ratio),
  };
}

// Where the image lies when the image point `centre` is at the window's
// centre, in device pixels, fractions included.
export function placement(
  centre: Point,
  z: number,
  window: Size,
  image: Size,
  ratio: number,
): Placement {
  return {
    x: (window.width * ratio) / 2 - centre.x * z,
    y: (window.height * ratio) / 2 - centre.y * z,
    width: image.width * z,
    height: image.height * z,
  };
}

// The zoom as the viewer shows it: a whole-number percentage.
export function zoomText(z: number): string {
  return `${String(Math.round(z * 100))}%`;
}

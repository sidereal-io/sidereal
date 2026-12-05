/*
 * The image viewer's renderer: OpenSeadragon draws the expanded image from
 * the asset page's own `<img>`, with no request. This is the only module
 * that imports OpenSeadragon, so another renderer can replace it behind
 * `createRenderer` with no change to the viewer.
 *
 * Units are those of `viewerGeometry`: a zoom `z` counts device pixels per
 * image pixel, image points are in image pixels, and window points and
 * movements are in CSS pixels.
 */
import OpenSeadragon from "openseadragon";
import {
  clampCentre,
  clampZoom,
  cssScale,
  fitZoom,
  maxZoom,
  type Point,
  type Size,
} from "./viewerGeometry.ts";

/* ------------------------------------------------------------------------
 * The typed boundary. OpenSeadragon 6.1.1's types lack some hooks the
 * renderer relies on. Each is declared here, with one cast from the pinned
 * types, and no other line of this module casts an OpenSeadragon type.
 * ---------------------------------------------------------------------- */

// The canvas drawer's own hooks (issue #561): its 2D context, the frame it
// draws, the overlap rule that stretches tiles, and the step that restores
// smoothing after every change of the canvas's backing store.
interface CanvasDrawerHooks {
  context: CanvasRenderingContext2D;
  draw(tiledImages: OpenSeadragon.TiledImage[]): void;
  minimumOverlapRequired(tiledImage: OpenSeadragon.TiledImage): boolean;
  _updateImageSmoothingEnabled(context: CanvasRenderingContext2D): void;
}

const HookedCanvasDrawer = OpenSeadragon.CanvasDrawer as unknown as new (
  options: OpenSeadragon.DrawerConstructorParameters,
) => OpenSeadragon.CanvasDrawer & CanvasDrawerHooks;

// `tabIndex: ""` makes OpenSeadragon set no `tabindex` on its canvas, so the
// canvas cannot take focus, by Tab or by script. The types allow a number
// only.
function unfocusableCanvas(): OpenSeadragon.Options {
  return { tabIndex: "" } as unknown as OpenSeadragon.Options;
}

// OpenSeadragon keeps the ratio it draws with in `pixelDensityRatio`, set
// once at load and clamped to at least 1 (issue #562). The types declare it
// a constant, and `getCurrentPixelDensityRatio` a plain function.
interface PixelDensity {
  pixelDensityRatio: number;
  getCurrentPixelDensityRatio: () => number;
}

function setPixelDensityRatio(ratio: number): void {
  (OpenSeadragon as unknown as PixelDensity).pixelDensityRatio = ratio;
}

// OpenSeadragon's own window `resize` handler reads this, so it must never
// write back a clamped value (issue #562).
function readRatioUnclamped(): void {
  (OpenSeadragon as unknown as PixelDensity).getCurrentPixelDensityRatio = () =>
    window.devicePixelRatio || 1;
}

// The viewport's zoom limits, which its types do not declare.
interface ViewportLimits {
  minZoomLevel: number;
  maxZoomLevel: number;
}

function setZoomLimits(
  viewport: OpenSeadragon.Viewport,
  min: number,
  max: number,
): void {
  const limits = viewport as unknown as ViewportLimits;
  limits.minZoomLevel = min;
  limits.maxZoomLevel = max;
}

// A level's pixel ratio, as OpenSeadragon's level choice reads it: a point,
// though the types declare a number.
function levelPixelRatio(
  source: OpenSeadragon.TileSource,
  level: number,
): OpenSeadragon.Point {
  return source.getPixelRatio(level) as unknown as OpenSeadragon.Point;
}

/* ---------------------------------------------------------------------- */

// What the renderer reports to its caller.
export type RendererEvent =
  // A frame was drawn: its zoom and centre, whether it was smoothed, and
  // whether full-resolution tiles (or, below 100%, the level drawn on top)
  // covered the view.
  | {
      type: "frame";
      zoom: number;
      centre: Point;
      smoothing: boolean;
      complete: boolean;
    }
  // The first complete frame with no resize pending: the caller may remove
  // its placeholder.
  | { type: "ready" }
  // A double-click on the image, at a point in the window, in CSS pixels.
  | { type: "double-click"; at: Point };

// The view the renderer shows now.
export interface View {
  zoom: number;
  centre: Point;
  fit: number;
}

// The view a resize keeps: fit, or a zoom (raised to the new fit if needed).
export type KeptView = "fit" | { zoom: number };

export interface Renderer {
  // Sets the zoom, clamped to fit…800%, around a point in the window (CSS
  // pixels from the window's top-left corner), or around the window's
  // centre. Immediately.
  zoomTo(zoom: number, at?: Point): void;
  // Multiplies the zoom by a factor, clamped, around the window's centre.
  zoomBy(factor: number): void;
  // Moves the view over the image by CSS pixels, within the pan limits: a
  // positive `x` shows more of the image's right side.
  panBy(x: number, y: number): void;
  // Shows the whole image at fit, centred.
  fit(): void;
  // Reads the window's size and device pixel ratio again and keeps a view.
  resize(keep: KeptView): void;
  // Forgets every tile and loads the view's tiles again from the `<img>`.
  retry(): void;
  view(): View;
  destroy(): void;
}

// OpenSeadragon cuts the image into tiles this size, at each level.
const tileSize = 1024;

// A zoom or centre this close counts as unchanged.
const tolerance = 1e-9;

// Each level of the image, from 0 (smallest) to the top level (full
// resolution), is half the size of the one above.
function levelScale(level: number, topLevel: number): number {
  return 1 / 2 ** (topLevel - level);
}

// OpenSeadragon's default `minPixelRatio`, which the renderer keeps.
const minPixelRatio = 0.5;

// The level that a frame at zoom `z` needs to cover its view: the top level
// at 100% and above; below it, the level OpenSeadragon draws on top. That is
// the highest level whose render ratio, viewer pixels per level pixel, is at
// least `minPixelRatio`, worked out with OpenSeadragon's own expression, so
// a zoom on a level's boundary, such as fit at exactly 50% at a ratio of 1,
// gives the level it draws.
function neededLevel(
  z: number,
  topLevel: number,
  viewport: OpenSeadragon.Viewport,
  tiledImage: OpenSeadragon.TiledImage,
): number {
  if (z >= 1 - tolerance) return topLevel;
  const scale = tiledImage.getBounds(true).width;
  for (let level = topLevel; level > 0; level -= 1) {
    const ratio =
      viewport.deltaPixelsFromPointsNoRotate(
        levelPixelRatio(tiledImage.source, level),
        true,
      ).x * scale;
    if (ratio >= minPixelRatio) return level;
  }
  return 0;
}

// Draws one tile's region of the decoded image on a new canvas, with no
// request. Levels below full resolution are shrunk at high quality.
function cutTile(
  image: HTMLImageElement,
  level: number,
  topLevel: number,
  x: number,
  y: number,
): CanvasRenderingContext2D {
  const scale = levelScale(level, topLevel);
  const levelWidth = image.naturalWidth * scale;
  const levelHeight = image.naturalHeight * scale;
  const left = x * tileSize;
  const top = y * tileSize;
  const width = Math.min(tileSize, levelWidth - left);
  const height = Math.min(tileSize, levelHeight - top);
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(width));
  canvas.height = Math.max(1, Math.round(height));
  const context = canvas.getContext("2d");
  if (!context) throw new Error("No 2D canvas context for a tile.");
  if (level === topLevel) {
    context.imageSmoothingEnabled = false;
  } else {
    context.imageSmoothingEnabled = true;
    context.imageSmoothingQuality = "high";
  }
  context.drawImage(
    image,
    left / scale,
    top / scale,
    width / scale,
    height / scale,
    0,
    0,
    canvas.width,
    canvas.height,
  );
  return context;
}

// Whether a frame's tiles cover every tile of the grid that the view needs
// at `level`: each in the list, at that level, and loaded.
function covers(
  list: OpenSeadragon.DrawTileInfo[],
  level: number,
  topLevel: number,
  view: { left: number; top: number; right: number; bottom: number },
  image: Size,
): boolean {
  const scale = levelScale(level, topLevel);
  const left = Math.max(0, view.left) * scale;
  const top = Math.max(0, view.top) * scale;
  const right = Math.min(image.width, view.right) * scale;
  const bottom = Math.min(image.height, view.bottom) * scale;
  if (right <= left || bottom <= top) return list.length > 0;
  const firstX = Math.floor(left / tileSize);
  const firstY = Math.floor(top / tileSize);
  const lastX = Math.ceil(right / tileSize) - 1;
  const lastY = Math.ceil(bottom / tileSize) - 1;
  const loaded = new Set<string>();
  for (const { tile } of list) {
    if (tile.level === level && tile.loaded) {
      loaded.add(`${String(tile.x)},${String(tile.y)}`);
    }
  }
  for (let y = firstY; y <= lastY; y += 1) {
    for (let x = firstX; x <= lastX; x += 1) {
      if (!loaded.has(`${String(x)},${String(y)}`)) return false;
    }
  }
  return true;
}

// Starts OpenSeadragon in `container`, drawing the decoded `image` at fit.
// `onChange` hears each drawn frame, `ready` once, and each double-click.
export function createRenderer(
  container: HTMLElement,
  image: HTMLImageElement,
  onChange: (event: RendererEvent) => void,
): Renderer {
  const size: Size = { width: image.naturalWidth, height: image.naturalHeight };
  let ratio = window.devicePixelRatio || 1;

  // Issue #562: draw at the real device pixel ratio, unclamped, from the
  // first frame.
  readRatioUnclamped();
  setPixelDensityRatio(ratio);

  // A resize to apply on the next `viewport-change`, after OpenSeadragon's
  // own resize step (design decision 5).
  let pendingResize: { keep: KeptView; centre: Point } | null = null;
  let isReady = false;
  let destroyed = false;
  // The last frame the drawer drew.
  let frame = { complete: false, smoothing: true };

  const source = new OpenSeadragon.TileSource({
    width: size.width,
    height: size.height,
    tileSize,
    tileOverlap: 0,
  });
  const topLevel = source.maxLevel;
  // Never fetched: only the tile cache's key.
  source.getTileUrl = (level, x, y) =>
    `sidereal-image-viewer:${String(level)}/${String(x)}_${String(y)}`;
  // No request: each tile is cut from the decoded `<img>` (D16).
  source.downloadTileStart = (job) => {
    try {
      const { level, x, y } = job.tile;
      job.finish(cutTile(image, level, topLevel, x, y), null, "context2d");
    } catch (error) {
      job.fail(error instanceof Error ? error.message : "Tile failed.", null);
    }
  };
  source.downloadTileAbort = () => undefined;

  // The canvas drawer, with the changes design decision 2 lists.
  let drawer: SharpDrawer | null = null;
  class SharpDrawer extends HookedCanvasDrawer {
    private smoothing = true;

    constructor(options: OpenSeadragon.DrawerConstructorParameters) {
      super(options);
      // OpenSeadragon makes the one drawer; keep it to set smoothing.
      // eslint-disable-next-line @typescript-eslint/no-this-alias
      drawer = this;
    }

    // Issue #561: draw each tile exactly over its own place, not one CSS
    // pixel larger.
    override minimumOverlapRequired(): boolean {
      return false;
    }

    // Setting the canvas's size resets its 2D context; OpenSeadragon then
    // restores only `imageSmoothingEnabled`. Keep the quality high too.
    override _updateImageSmoothingEnabled(
      context: CanvasRenderingContext2D,
    ): void {
      super._updateImageSmoothingEnabled(context);
      context.imageSmoothingQuality = "high";
    }

    smooth(on: boolean): void {
      if (on === this.smoothing) return;
      this.smoothing = on;
      this.setImageSmoothingEnabled(on);
    }

    // Reads each tiled image's tile list once, as OpenSeadragon's own
    // `_drawTiles` does, works out the frame's coverage from it, and sets
    // the frame's smoothing before any tile is drawn.
    override draw(tiledImages: OpenSeadragon.TiledImage[]): void {
      frame = { complete: false, smoothing: this.smoothing };
      for (const tiledImage of tiledImages) {
        const read = tiledImage.getTilesToDraw.bind(tiledImage);
        tiledImage.getTilesToDraw = () => {
          const list = read();
          const z = currentZoom();
          const bounds = this.viewport.viewportToImageRectangle(
            this.viewport.getBounds(true),
          );
          const complete = covers(
            list,
            neededLevel(z, topLevel, this.viewport, tiledImage),
            topLevel,
            {
              left: bounds.x,
              top: bounds.y,
              right: bounds.x + bounds.width,
              bottom: bounds.y + bounds.height,
            },
            size,
          );
          const smoothing = z < 1 - tolerance || !complete;
          this.smooth(smoothing);
          frame = { complete, smoothing };
          return list;
        };
      }
      try {
        super.draw(tiledImages);
      } finally {
        for (const tiledImage of tiledImages) {
          Reflect.deleteProperty(tiledImage, "getTilesToDraw");
        }
      }
    }
  }

  const viewer = OpenSeadragon({
    element: container,
    tileSources: [source],
    drawer: SharpDrawer,
    ...unfocusableCanvas(),
    showNavigationControl: false,
    keyboardNavEnabled: false,
    // Issue #561: never draw tiles on a second canvas and scale it up.
    smoothTileEdgesMinZoom: Infinity,
    imageSmoothingEnabled: true,
    blendTime: 0,
    alwaysBlend: false,
    autoResize: false,
    // Panning limits are the renderer's own (`clampCentre`).
    constrainDuringPan: false,
    gestureSettingsMouse: gestures(),
    gestureSettingsTouch: gestures(),
    gestureSettingsPen: gestures(),
    gestureSettingsUnknown: gestures(),
  });

  function gestures(): OpenSeadragon.GestureSettings {
    return {
      dragToPan: true,
      scrollToZoom: true,
      pinchToZoom: true,
      zoomToRefPoint: true,
      clickToZoom: false,
      dblClickToZoom: false,
      dblClickDragToZoom: false,
      flickEnabled: false,
      pinchRotate: false,
    };
  }

  function opened(): boolean {
    return viewer.world.getItemCount() > 0;
  }

  function windowSize(): Size {
    const { x, y } = viewer.viewport.getContainerSize();
    return { width: x, height: y };
  }

  function fitNow(): number {
    return fitZoom(windowSize(), size, ratio);
  }

  function toViewportZoom(z: number): number {
    return viewer.viewport.imageToViewportZoom(z / ratio);
  }

  function currentZoom(): number {
    if (!opened()) return fitNow();
    return (
      viewer.viewport.viewportToImageZoom(viewer.viewport.getZoom(true)) * ratio
    );
  }

  function currentCentre(): Point {
    if (!opened()) return { x: size.width / 2, y: size.height / 2 };
    const { x, y } = viewer.viewport.viewportToImageCoordinates(
      viewer.viewport.getCenter(true),
    );
    return { x, y };
  }

  function setLimits(): void {
    setZoomLimits(
      viewer.viewport,
      toViewportZoom(fitNow()),
      toViewportZoom(maxZoom),
    );
  }

  function showCentre(centre: Point): void {
    viewer.viewport.panTo(
      viewer.viewport.imageToViewportCoordinates(centre.x, centre.y),
      true,
    );
  }

  // Sets a view at once: the zoom, then the centre, clamped.
  function show(z: number, centre: Point): void {
    viewer.viewport.zoomTo(toViewportZoom(z), undefined, true);
    showCentre(clampCentre(centre, z, windowSize(), size, ratio));
  }

  function middle(): Point {
    return { x: size.width / 2, y: size.height / 2 };
  }

  function near(a: Point, b: Point): boolean {
    return Math.abs(a.x - b.x) <= tolerance && Math.abs(a.y - b.y) <= tolerance;
  }

  viewer.addHandler("open", () => {
    setLimits();
    show(fitNow(), middle());
  });

  // Runs after OpenSeadragon moves the view one step and before it draws
  // that frame, so every limit holds for the frame being drawn.
  viewer.addHandler("viewport-change", () => {
    if (destroyed || !opened()) return;
    let moved = false;
    let z: number;
    if (pendingResize) {
      // OpenSeadragon's own resize step has run: set the saved view again,
      // with the new window's limits (design decision 5).
      const { keep, centre } = pendingResize;
      pendingResize = null;
      setLimits();
      const fit = fitNow();
      z = keep === "fit" ? fit : clampZoom(Math.max(keep.zoom, fit), fit);
      show(z, keep === "fit" ? middle() : centre);
      moved = true;
    } else {
      z = currentZoom();
      const fit = fitNow();
      // Only a zoom past a limit is reset; a zoom inside the limits keeps
      // its spring's target and zoom point, so a wheel zoom runs on.
      if (z < fit - tolerance || z > maxZoom + tolerance) {
        z = clampZoom(z, fit);
        viewer.viewport.zoomTo(toViewportZoom(z), undefined, true);
        moved = true;
      }
      const centre = currentCentre();
      const clamped = clampCentre(centre, z, windowSize(), size, ratio);
      if (!near(centre, clamped)) {
        showCentre(clamped);
        moved = true;
      }
    }
    // Sharp from 100% up, assuming coverage; the drawer confirms it when it
    // reads the frame's tiles.
    drawer?.smooth(z < 1 - tolerance);
    // Place the tiles again for the corrected view, before the draw.
    if (moved) viewer.world.update(true);
  });

  // Runs straight after each draw.
  viewer.addHandler("update-viewport", () => {
    if (destroyed || !opened()) return;
    onChange({
      type: "frame",
      zoom: currentZoom(),
      centre: currentCentre(),
      smoothing: frame.smoothing,
      complete: frame.complete,
    });
    if (!isReady && frame.complete && !pendingResize) {
      isReady = true;
      onChange({ type: "ready" });
    }
  });

  // The renderer pans by the drag's movement itself, within its limits:
  // OpenSeadragon's `constrainDuringPan` drops a whole step at the edge.
  viewer.addHandler("canvas-drag", (event) => {
    event.preventDefaultAction = true;
    if (!opened()) return;
    const scale = currentZoom() / ratio;
    const centre = currentCentre();
    showCentre(
      clampCentre(
        {
          x: centre.x - event.delta.x / scale,
          y: centre.y - event.delta.y / scale,
        },
        currentZoom(),
        windowSize(),
        size,
        ratio,
      ),
    );
  });

  // A two-finger pinch pans by the move of the point between the fingers
  // and zooms around it. OpenSeadragon's own pinch zooms around that point
  // through its centre spring's target only, so the point drifts; the
  // renderer works out the view itself, within its limits.
  viewer.addHandler("canvas-pinch", (event) => {
    event.preventDefaultPanAction = true;
    event.preventDefaultZoomAction = true;
    event.preventDefaultRotateAction = true;
    if (!opened() || event.lastDistance <= 0) return;
    const window = windowSize();
    const before = cssScale(currentZoom(), ratio);
    const z = clampZoom(
      currentZoom() * (event.distance / event.lastDistance),
      fitNow(),
    );
    const after = cssScale(z, ratio);
    const centre = currentCentre();
    // The image point that was under the last centre goes under the new one.
    const last = {
      x: centre.x + (event.lastCenter.x - window.width / 2) / before,
      y: centre.y + (event.lastCenter.y - window.height / 2) / before,
    };
    show(z, {
      x: last.x - (event.center.x - window.width / 2) / after,
      y: last.y - (event.center.y - window.height / 2) / after,
    });
  });

  // The tiles that failed to load, for `Retry` to ask for again.
  const failedTiles = new Set<OpenSeadragon.Tile>();
  viewer.addHandler("tile-load-failed", (event) => {
    failedTiles.add(event.tile);
  });

  viewer.addHandler("canvas-double-click", (event) => {
    event.preventDefaultAction = true;
    const box = container.getBoundingClientRect();
    onChange({
      type: "double-click",
      at: { x: box.left + event.position.x, y: box.top + event.position.y },
    });
  });

  // OpenSeadragon's own keys, such as `r` to rotate, do nothing.
  viewer.addHandler("canvas-key", (event) => {
    event.preventDefaultAction = true;
    event.preventVerticalPan = true;
    event.preventHorizontalPan = true;
  });

  // A click leaves focus where it was, on a viewer button.
  function keepFocus(event: MouseEvent): void {
    event.preventDefault();
  }
  container.addEventListener("mousedown", keepFocus);
  container.setAttribute("role", "img");
  container.setAttribute("aria-label", image.alt);

  return {
    zoomTo(zoom, at) {
      if (!opened()) return;
      const z = clampZoom(zoom, fitNow());
      if (at) {
        // The image point under `at` stays there. OpenSeadragon's own zoom
        // point only shifts the centre spring's target, not its current
        // value, so the renderer works out the new centre itself.
        const box = container.getBoundingClientRect();
        const window = windowSize();
        const offset = {
          x: at.x - box.left - window.width / 2,
          y: at.y - box.top - window.height / 2,
        };
        const before = cssScale(currentZoom(), ratio);
        const after = cssScale(z, ratio);
        const centre = currentCentre();
        show(z, {
          x: centre.x + offset.x / before - offset.x / after,
          y: centre.y + offset.y / before - offset.y / after,
        });
      } else {
        show(z, currentCentre());
      }
    },
    zoomBy(factor) {
      if (!opened()) return;
      show(clampZoom(currentZoom() * factor, fitNow()), currentCentre());
    },
    panBy(x, y) {
      if (!opened()) return;
      const z = currentZoom();
      const scale = z / ratio;
      const centre = currentCentre();
      showCentre(
        clampCentre(
          { x: centre.x + x / scale, y: centre.y + y / scale },
          z,
          windowSize(),
          size,
          ratio,
        ),
      );
    },
    fit() {
      if (!opened()) return;
      show(fitNow(), middle());
    },
    resize(keep) {
      if (destroyed) return;
      // A second call before OpenSeadragon applies the first, as when both
      // `resize` and the ratio query's `change` fire, reads the old view
      // with the new ratio. The first call's view is the one to keep.
      pendingResize ??= { keep, centre: currentCentre() };
      ratio = window.devicePixelRatio || 1;
      setPixelDensityRatio(ratio);
      viewer.forceResize();
    },
    retry() {
      if (!opened()) return;
      // OpenSeadragon marks a tile that failed as missing, and `reset()`
      // leaves that mark, so the tile would never be asked for again.
      for (const tile of failedTiles) tile.exists = true;
      failedTiles.clear();
      viewer.world.getItemAt(0).reset();
      viewer.forceRedraw();
    },
    view() {
      return { zoom: currentZoom(), centre: currentCentre(), fit: fitNow() };
    },
    destroy() {
      if (destroyed) return;
      destroyed = true;
      container.removeEventListener("mousedown", keepFocus);
      viewer.destroy();
    },
  };
}

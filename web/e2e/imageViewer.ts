/*
 * Helpers for the image viewer's browser checks (tasks 4.1 to 4.4): PNGs
 * made here, so the journey needs no committed file, and a library that
 * runs in the page. The library logs each frame the renderer draws, with
 * the pixels it drew, and compares device pixels with the image as the
 * browser decoded it.
 */
import { deflateSync } from "node:zlib";
import { expect, type Page } from "@playwright/test";

export type Rgb = [number, number, number];

const crcTable = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

function crc32(bytes: Buffer): number {
  let c = 0xffffffff;
  for (const byte of bytes) c = crcTable[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type: string, data: Buffer): Buffer {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

// An 8-bit RGB PNG of `width` by `height`, each pixel from `pixel`.
export function png(
  width: number,
  height: number,
  pixel: (x: number, y: number) => Rgb,
): Buffer {
  const stride = width * 3 + 1;
  const raw = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      raw.set(pixel(x, y), y * stride + 1 + x * 3);
    }
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

// A busy pattern: each pixel differs from each neighbour by 60 in red or
// green, and a slow blue ramp tells apart blocks of 4 pixels, so a shift of
// whole periods shows too. No channel goes below 30, so no pixel is near the
// viewer's background, `obsidian-950` (11, 10, 15).
export function busy(x: number, y: number): Rgb {
  return [
    30 + 60 * (x % 4),
    30 + 60 * (y % 4),
    30 + 5 * ((Math.floor(x / 4) * 5 + Math.floor(y / 4) * 3) % 40),
  ];
}

// A colour difference below the pattern's neighbour difference of 60.
export const tolerance = 12;

// The huge image's striped region: alternating black and white one-pixel
// vertical stripes, away from the image's centre.
export const stripes = { x: 600, y: 600, width: 1200, height: 1200 };

export function huge(x: number, y: number): Rgb {
  if (
    x >= stripes.x &&
    x < stripes.x + stripes.width &&
    y >= stripes.y &&
    y < stripes.y + stripes.height
  ) {
    return x % 2 === 0 ? [0, 0, 0] : [255, 255, 255];
  }
  return busy(x, y);
}

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface View {
  zoom: number;
  centre: { x: number; y: number };
  smoothing: boolean;
  complete: boolean;
  // The window in CSS pixels, and the device pixel ratio.
  width: number;
  height: number;
  ratio: number;
}

// What a pixel check found.
export interface Check {
  ok: boolean;
  reason: string;
  // Lengths of the runs of one colour along each row, in device pixels,
  // not counting the first and last run of a row.
  runs: number[];
}

// One frame in the frame log, as the page reports it back.
export interface LoggedFrame extends View {
  time: number;
  loading: boolean;
  error: boolean;
  checks: Check[];
}

export type Mode = "sharp" | "smoothed" | "covered" | "background" | "grey";

// A region of the window, in device pixels, to check on each logged frame,
// and how: `sharp`, `smoothed`, `covered` (full alpha and not the
// background), or `background` (the background colour, or transparent so
// the background shows), or `grey` (mid grey, within a tenth of the range
// from black to white, with full alpha). `auto` is `sharp` at a zoom of 1 or more with
// `data-complete` true, and `smoothed` otherwise.
export interface Probe {
  rect: Rect;
  mode: Mode | "auto";
}

declare global {
  interface Window {
    imageViewerChecks: InPage;
  }
}

interface InPage {
  view(): View | null;
  log: LoggedFrame[];
  startLog(probes: Probe[]): void;
  stopLog(): LoggedFrame[];
  checkCanvas(rect: Rect, mode: Mode, view?: View): Check;
  checkScreenshot(png: string, rect: Rect, mode: Mode): Promise<Check>;
  watchOpening(points: OpeningPoints): void;
  stopOpening(): OpeningFrame[];
  watchSharp(rect: Rect, view: View): void;
  stopSharp(): string[];
}

// Device points to read on every animation frame while the viewer opens:
// `inside` must show the image, `outside` the background. `outside` is read
// only once the window has `outsideFrom` CSS pixels' width.
export interface OpeningPoints {
  inside: [number, number][];
  outside: [number, number][];
  outsideFrom: number;
}

export interface OpeningFrame {
  open: boolean;
  placeholder: boolean;
  size: number[];
  width: number;
  // The first point that failed, with its colour, or empty.
  insideBad: string;
  outsideBad: string;
}

// The library that runs in the page. It must stand alone: Playwright sends
// its source text.
function installInPage() {
  const backgroundColour = [11, 10, 15];
  const near = (a: ArrayLike<number>, b: ArrayLike<number>, by: number) =>
    Math.abs(a[0] - b[0]) <= by &&
    Math.abs(a[1] - b[1]) <= by &&
    Math.abs(a[2] - b[2]) <= by;
  const colourTolerance = 12;

  function dialog(): HTMLDialogElement | null {
    return document.querySelector("dialog.image-viewer[open]");
  }
  function view(): View | null {
    const open = dialog();
    if (!open || open.dataset.zoom === undefined) return null;
    const [x, y] = (open.dataset.centre ?? "0,0").split(",").map(Number);
    return {
      zoom: Number(open.dataset.zoom),
      centre: { x, y },
      smoothing: open.dataset.smoothing === "true",
      complete: open.dataset.complete === "true",
      width: window.innerWidth,
      height: window.innerHeight,
      ratio: window.devicePixelRatio,
    };
  }
  // The canvas on top: the placeholder while it shows, else the renderer's.
  function topCanvas(): HTMLCanvasElement | null {
    const open = dialog();
    return (
      open?.querySelector<HTMLCanvasElement>(".image-viewer-placeholder") ??
      open?.querySelector<HTMLCanvasElement>(".image-viewer-stage canvas") ??
      null
    );
  }

  // The asset page's image, as the browser decoded it, a region at a time.
  let decodedCache: { key: string; data: ImageData } | null = null;
  function decoded(rect: Rect): ImageData {
    const image = document.querySelector<HTMLImageElement>("img.asset-image");
    if (!image) throw new Error("no asset image");
    const key = [image.src, rect.x, rect.y, rect.width, rect.height].join(" ");
    if (decodedCache?.key === key) return decodedCache.data;
    const canvas = document.createElement("canvas");
    canvas.width = rect.width;
    canvas.height = rect.height;
    const context = canvas.getContext("2d", { willReadFrequently: true });
    if (!context) throw new Error("no 2D context");
    context.imageSmoothingEnabled = false;
    context.drawImage(
      image,
      rect.x,
      rect.y,
      rect.width,
      rect.height,
      0,
      0,
      rect.width,
      rect.height,
    );
    const data = context.getImageData(0, 0, rect.width, rect.height);
    decodedCache = { key, data };
    return data;
  }

  // Checks device pixels `pixels`, read at `rect` in the window, against the
  // decoded image under `view`.
  function check(pixels: ImageData, rect: Rect, mode: Mode, v: View): Check {
    const image = document.querySelector<HTMLImageElement>("img.asset-image");
    if (!image) return { ok: false, reason: "no asset image", runs: [] };
    const half = { x: (v.width * v.ratio) / 2, y: (v.height * v.ratio) / 2 };
    const toImage = (dx: number, dy: number) => ({
      u: v.centre.x + (dx - half.x) / v.zoom,
      v: v.centre.y + (dy - half.y) / v.zoom,
    });
    const at = (i: number, j: number) => {
      const k = (j * pixels.width + i) * 4;
      return pixels.data.subarray(k, k + 4);
    };
    const runs: number[] = [];
    if (mode === "grey") {
      for (let j = 0; j < rect.height; j += 1) {
        for (let i = 0; i < rect.width; i += 1) {
          const c = at(i, j);
          if (
            c[3] !== 255 ||
            [0, 1, 2].some((k) => Math.abs(c[k] - 127.5) > 25.5)
          ) {
            return {
              ok: false,
              reason: `not mid grey at ${String(rect.x + i)},${String(rect.y + j)}: ${String([...c])}`,
              runs,
            };
          }
        }
      }
      return { ok: true, reason: "", runs };
    }
    if (mode === "background") {
      for (let j = 0; j < rect.height; j += 1) {
        for (let i = 0; i < rect.width; i += 1) {
          const c = at(i, j);
          if (c[3] !== 0 && !near(c, backgroundColour, colourTolerance)) {
            return {
              ok: false,
              reason: `not background at ${String(rect.x + i)},${String(rect.y + j)}: ${String([...c])}`,
              runs,
            };
          }
        }
      }
      return { ok: true, reason: "", runs };
    }
    // The decoded pixels the region can map to, with a margin.
    const a = toImage(rect.x, rect.y);
    const b = toImage(rect.x + rect.width, rect.y + rect.height);
    const box = {
      x: Math.max(0, Math.floor(a.u) - 2),
      y: Math.max(0, Math.floor(a.v) - 2),
      width: 0,
      height: 0,
    };
    box.width = Math.min(image.naturalWidth, Math.ceil(b.u) + 3) - box.x;
    box.height = Math.min(image.naturalHeight, Math.ceil(b.v) + 3) - box.y;
    const source = decoded(box);
    const sourceAt = (x: number, y: number) => {
      const i = x - box.x;
      const j = y - box.y;
      if (i < 0 || j < 0 || i >= box.width || j >= box.height) return null;
      const k = (j * box.width + i) * 4;
      return source.data.subarray(k, k + 4);
    };
    let unmatched = 0;
    for (let j = 0; j < rect.height; j += 1) {
      for (let i = 0; i < rect.width; i += 1) {
        const c = at(i, j);
        const where = `${String(rect.x + i)},${String(rect.y + j)}`;
        if (c[3] !== 255) {
          return {
            ok: false,
            reason: `alpha ${String(c[3])} at ${where}`,
            runs,
          };
        }
        if (near(c, backgroundColour, colourTolerance)) {
          return { ok: false, reason: `background at ${where}`, runs };
        }
        if (mode === "covered") continue;
        const p = toImage(rect.x + i + 0.5, rect.y + j + 0.5);
        if (mode === "sharp") {
          const xs = [Math.floor(p.u)];
          const ys = [Math.floor(p.v)];
          const fx = p.u - xs[0];
          const fy = p.v - ys[0];
          if (fx < 0.01) xs.push(xs[0] - 1);
          if (fx > 0.99) xs.push(xs[0] + 1);
          if (fy < 0.01) ys.push(ys[0] - 1);
          if (fy > 0.99) ys.push(ys[0] + 1);
          const match = xs.some((x) =>
            ys.some((y) => {
              const s = sourceAt(x, y);
              return s !== null && near(c, s, colourTolerance);
            }),
          );
          if (!match) {
            const s = sourceAt(xs[0], ys[0]);
            return {
              ok: false,
              reason: `not sharp at ${where} (image ${p.u.toFixed(3)},${p.v.toFixed(3)}): ${String([...c].slice(0, 3))} against ${String(s ? [...s].slice(0, 3) : "none")}`,
              runs,
            };
          }
        } else {
          const x0 = Math.floor(p.u - 0.5);
          const y0 = Math.floor(p.v - 0.5);
          const match = [0, 1].some((dx) =>
            [0, 1].some((dy) => {
              const s = sourceAt(x0 + dx, y0 + dy);
              return s !== null && near(c, s, colourTolerance);
            }),
          );
          if (!match) unmatched += 1;
        }
      }
    }
    if (mode === "smoothed" && unmatched === 0) {
      return { ok: false, reason: "no smoothed pixel", runs };
    }
    // Runs of one colour along each row: each image pixel's block width.
    for (let j = 0; j < rect.height; j += 1) {
      const row: number[] = [];
      let length = 1;
      for (let i = 1; i < rect.width; i += 1) {
        if (near(at(i, j), at(i - 1, j), colourTolerance)) length += 1;
        else {
          row.push(length);
          length = 1;
        }
      }
      runs.push(...row.slice(1));
    }
    return { ok: true, reason: "", runs };
  }

  function readCanvas(canvas: HTMLCanvasElement, rect: Rect): ImageData {
    const context = canvas.getContext("2d");
    if (!context) throw new Error("no 2D context");
    return context.getImageData(rect.x, rect.y, rect.width, rect.height);
  }

  let observer: MutationObserver | null = null;
  let probes: Probe[] = [];
  const library: InPage = {
    view,
    log: [],
    startLog(next) {
      observer?.disconnect();
      probes = next;
      library.log = [];
      // `data-complete` is the last attribute the viewer writes for each
      // frame, straight after the renderer drew it, so the callback reads
      // each frame's pixels before the next one is drawn.
      observer = new MutationObserver((records) => {
        for (const record of records) {
          if (record.attributeName !== "data-complete") continue;
          const v = view();
          const canvas = topCanvas();
          if (!v || !canvas) continue;
          const open = dialog();
          const zoomText = open?.querySelector(".viewer-zoom")?.textContent;
          library.log.push({
            ...v,
            time: performance.now(),
            loading: zoomText?.includes("loading") ?? false,
            error: open?.querySelector('[role="alert"]') !== null,
            checks: probes.map((probe) => {
              const mode =
                probe.mode === "auto"
                  ? v.zoom >= 1 && v.complete
                    ? "sharp"
                    : "smoothed"
                  : probe.mode;
              return check(readCanvas(canvas, probe.rect), probe.rect, mode, v);
            }),
          });
        }
      });
      observer.observe(document.body, {
        subtree: true,
        attributes: true,
        attributeFilter: ["data-complete"],
      });
    },
    stopLog() {
      observer?.disconnect();
      observer = null;
      return library.log;
    },
    checkCanvas(rect, mode, given) {
      const v = given ?? view();
      const canvas = topCanvas();
      if (!v || !canvas) return { ok: false, reason: "no frame", runs: [] };
      return check(readCanvas(canvas, rect), rect, mode, v);
    },
    async checkScreenshot(source, rect, mode) {
      const v = view();
      if (!v) return { ok: false, reason: "no frame", runs: [] };
      const image = new Image();
      image.src = `data:image/png;base64,${source}`;
      await image.decode();
      const canvas = document.createElement("canvas");
      canvas.width = rect.width;
      canvas.height = rect.height;
      const context = canvas.getContext("2d");
      if (!context) throw new Error("no 2D context");
      context.drawImage(
        image,
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        0,
        0,
        rect.width,
        rect.height,
      );
      return check(
        context.getImageData(0, 0, rect.width, rect.height),
        rect,
        mode,
        v,
      );
    },
    // Records, on every animation frame, whether the dialog is open and
    // the placeholder shows, and checks the given points of the canvas on
    // top.
    watchOpening(points) {
      const frames: OpeningFrame[] = [];
      let running = true;
      const pixel = (canvas: HTMLCanvasElement, [x, y]: [number, number]) =>
        readCanvas(canvas, { x, y, width: 1, height: 1 }).data;
      // Each animation frame posts a task, which runs once the frame has been
      // rendered, after every animation frame callback, the renderer's
      // draw included: it reads what that frame painted.
      const channel = new MessageChannel();
      const tick = () => {
        if (!running) return;
        // The window this frame is rendered for: its resize steps have run.
        channel.port2.postMessage(window.innerWidth);
        requestAnimationFrame(tick);
      };
      channel.port1.onmessage = (message: MessageEvent<number>) => {
        const width = message.data;
        if (!running) return;
        const open = dialog();
        const placeholder = open?.querySelector<HTMLCanvasElement>(
          ".image-viewer-placeholder",
        );
        const canvas = topCanvas();
        let insideBad = "";
        let outsideBad = "";
        if (open && canvas) {
          for (const point of points.inside) {
            const c = pixel(canvas, point);
            if (c[3] !== 255 || near(c, backgroundColour, colourTolerance)) {
              insideBad = `${String(point)}: ${String([...c])}`;
              break;
            }
          }
          if (width === points.outsideFrom) {
            for (const point of points.outside) {
              const c = pixel(canvas, point);
              if (c[3] !== 0 && !near(c, backgroundColour, colourTolerance)) {
                outsideBad = `${String(point)}: ${String([...c])} on ${canvas.className || "the renderer's canvas"} of ${String(canvas.width)} by ${String(canvas.height)}`;
                break;
              }
            }
          }
        } else if (open) {
          insideBad = "no canvas";
        }
        frames.push({
          open: open !== null,
          placeholder: placeholder !== null && placeholder !== undefined,
          size: placeholder ? [placeholder.width, placeholder.height] : [],
          width,
          insideBad,
          outsideBad,
        });
      };
      requestAnimationFrame(tick);
      library.stopOpening = () => {
        running = false;
        channel.port1.close();
        return frames;
      };
    },
    stopOpening() {
      return [];
    },
    // Checks, after every rendered frame while the dialog is open, that a
    // region of the canvas on top is sharp under a given view; returns each
    // frame's failure, or an empty string.
    watchSharp(rect, given) {
      const results: string[] = [];
      let running = true;
      const channel = new MessageChannel();
      const tick = () => {
        if (!running) return;
        channel.port2.postMessage(null);
        requestAnimationFrame(tick);
      };
      channel.port1.onmessage = () => {
        if (!running) return;
        const canvas = topCanvas();
        if (!dialog() || !canvas) return;
        results.push(
          check(readCanvas(canvas, rect), rect, "sharp", given).reason,
        );
      };
      requestAnimationFrame(tick);
      library.stopSharp = () => {
        running = false;
        channel.port1.close();
        return results;
      };
    },
    stopSharp() {
      return [];
    },
  };
  window.imageViewerChecks = library;
}

// Installs the library in every page the context opens.
export async function installChecks(page: Page) {
  await page.addInitScript(installInPage);
}

export async function currentView(page: Page): Promise<View> {
  const view = await page.evaluate(() => window.imageViewerChecks.view());
  if (!view) throw new Error("the image viewer reports no frame");
  return view;
}

// Waits until the zoom shown and the reported view stop changing.
export async function settled(page: Page): Promise<View> {
  let last = "";
  await expect
    .poll(
      async () => {
        await page.waitForTimeout(250);
        const view = await page.evaluate(() => window.imageViewerChecks.view());
        const now = JSON.stringify(view);
        const same = view !== null && now === last;
        last = now;
        return same;
      },
      { timeout: 15_000, intervals: [50] },
    )
    .toBe(true);
  return currentView(page);
}

// The image point under a window point, in CSS pixels.
export function imagePointAt(view: View, x: number, y: number) {
  const scale = view.zoom / view.ratio;
  return {
    x: view.centre.x + (x - view.width / 2) / scale,
    y: view.centre.y + (y - view.height / 2) / scale,
  };
}

// The window point, in CSS pixels, where an image point lies.
export function windowPointOf(view: View, x: number, y: number) {
  const scale = view.zoom / view.ratio;
  return {
    x: view.width / 2 + (x - view.centre.x) * scale,
    y: view.height / 2 + (y - view.centre.y) * scale,
  };
}

// Checks a region of a device-scale screenshot against the decoded image.
export async function checkScreenshot(page: Page, rect: Rect, mode: Mode) {
  const shot = await page.screenshot({ scale: "device" });
  return page.evaluate(
    ([source, region, how]) =>
      window.imageViewerChecks.checkScreenshot(source, region, how),
    [shot.toString("base64"), rect, mode] as const,
  );
}

// The tile size the renderer cuts the image into.
export const tileSize = 1024;

// A square region of `size` device pixels centred on an image point.
export function regionAround(
  view: View,
  x: number,
  y: number,
  size = 64,
): Rect {
  const point = windowPointOf(view, x, y);
  return {
    x: Math.round(point.x * view.ratio - size / 2),
    y: Math.round(point.y * view.ratio - size / 2),
    width: size,
    height: size,
  };
}

// The image pixels a region of device pixels covers.
export function imageSpan(view: View, rect: Rect) {
  const a = imagePointAt(view, rect.x / view.ratio, rect.y / view.ratio);
  const b = imagePointAt(
    view,
    (rect.x + rect.width) / view.ratio,
    (rect.y + rect.height) / view.ratio,
  );
  return { left: a.x, top: a.y, right: b.x, bottom: b.y };
}

// Whether a region lies inside the window, at least `margin` device pixels
// from each edge, clear of the floating bars.
export function clearOfEdges(view: View, rect: Rect, margin = 100) {
  return (
    rect.x >= margin &&
    rect.y >= margin &&
    rect.x + rect.width <= view.width * view.ratio - margin &&
    rect.y + rect.height <= view.height * view.ratio - margin
  );
}

// A region away from the window's edges and from every tile edge, over the
// image.
export function interiorRegion(view: View, size = 64): Rect {
  const width = view.width * view.ratio;
  const height = view.height * view.ratio;
  for (let y = 100; y + size <= height - 100; y += 16) {
    for (let x = 100; x + size <= width - 100; x += 16) {
      const rect = { x, y, width: size, height: size };
      const span = imageSpan(view, rect);
      const crosses = (a: number, b: number) =>
        Math.floor(a / tileSize) !== Math.floor(b / tileSize);
      if (
        span.left >= 1 &&
        span.top >= 1 &&
        !crosses(span.left - 1, span.right + 1) &&
        !crosses(span.top - 1, span.bottom + 1)
      ) {
        return rect;
      }
    }
  }
  throw new Error("no interior region in this view");
}

// Pans with the arrow keys until a region around an image point is clear
// of the window's edges.
export async function bringIntoView(page: Page, x: number, y: number) {
  const tried: string[] = [];
  for (let press = 0; press < 60; press += 1) {
    const view = await settled(page);
    const rect = regionAround(view, x, y);
    if (clearOfEdges(view, rect)) return view;
    tried.push(JSON.stringify({ view, rect }));
    const width = view.width * view.ratio;
    const height = view.height * view.ratio;
    const key =
      rect.x + rect.width > width - 100
        ? "ArrowRight"
        : rect.x < 100
          ? "ArrowLeft"
          : rect.y + rect.height > height - 100
            ? "ArrowDown"
            : "ArrowUp";
    await page.keyboard.press(key);
  }
  throw new Error(
    `image point ${String(x)},${String(y)} not brought into view: ${tried.slice(-3).join(" ")}`,
  );
}

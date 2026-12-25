import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import AssetPage from "./AssetPage.tsx";
import assetPageCss from "./AssetPage.css?raw";
import imageViewerCss from "./ImageViewer.css?raw";
import tokensCss from "./styles/tokens.css?raw";
import type {
  KeptView,
  Renderer,
  RendererEvent,
} from "./imageViewerRenderer.ts";
import {
  clampCentre,
  clampZoom,
  cssScale,
  fitZoom,
  type Point,
  type Size,
} from "./viewerGeometry.ts";

// jsdom has no canvas, so OpenSeadragon cannot run here. A fake renderer
// stands in for `imageViewerRenderer.ts`: it keeps a view by the rules of
// `viewerGeometry`, records each call, and reports a frame after each
// change. The browser journey proves the real renderer.
interface FakeRenderer extends Renderer {
  container: HTMLElement;
  image: HTMLImageElement;
  // Reports an event, as the real renderer does after a draw.
  report(event: RendererEvent): void;
  // Reports a frame of the current view.
  draw(complete?: boolean): void;
  // Whether the frames the fake reports after a change are complete.
  complete: boolean;
  calls: unknown[][];
}

const fakes = vi.hoisted(() => ({ made: [] as unknown[] }));

vi.mock("./imageViewerRenderer.ts", () => ({
  createRenderer: (
    container: HTMLElement,
    image: HTMLImageElement,
    onChange: (event: RendererEvent) => void,
  ) => {
    const fake = makeFakeRenderer(container, image, onChange);
    fakes.made.push(fake);
    return fake;
  },
}));

function makeFakeRenderer(
  container: HTMLElement,
  image: HTMLImageElement,
  onChange: (event: RendererEvent) => void,
): FakeRenderer {
  const size: Size = { width: image.naturalWidth, height: image.naturalHeight };
  // Like the real renderer, the fake keeps the window size and ratio it
  // shows until `resize` reads them again.
  const readWindow = (): Size => ({
    width: window.innerWidth,
    height: window.innerHeight,
  });
  let shown = readWindow();
  const windowNow = () => shown;
  let ratio = window.devicePixelRatio;
  const fit = () => fitZoom(windowNow(), size, ratio);
  let zoom = fit();
  let centre: Point = { x: size.width / 2, y: size.height / 2 };
  let destroyed = false;
  const calls: unknown[][] = [];

  function set(next: number, at?: Point) {
    const z = clampZoom(next, fit());
    if (at) {
      // Keep the image point under `at` where it is.
      const win = windowNow();
      const before = cssScale(zoom, ratio);
      const point = {
        x: centre.x + (at.x - win.width / 2) / before,
        y: centre.y + (at.y - win.height / 2) / before,
      };
      const after = cssScale(z, ratio);
      centre = {
        x: point.x - (at.x - win.width / 2) / after,
        y: point.y - (at.y - win.height / 2) / after,
      };
    }
    zoom = z;
    centre = clampCentre(centre, zoom, windowNow(), size, ratio);
  }

  const fake: FakeRenderer = {
    container,
    image,
    complete: true,
    calls,
    report(event) {
      if (!destroyed) onChange(event);
    },
    draw(complete = fake.complete) {
      fake.report({
        type: "frame",
        zoom,
        centre,
        smoothing: zoom < 1 || !complete,
        complete,
      });
    },
    zoomTo(next, at) {
      calls.push(["zoomTo", next, at]);
      set(next, at);
      fake.draw();
    },
    zoomBy(factor) {
      calls.push(["zoomBy", factor]);
      set(zoom * factor);
      fake.draw();
    },
    panBy(x, y) {
      calls.push(["panBy", x, y]);
      const scale = cssScale(zoom, ratio);
      centre = clampCentre(
        { x: centre.x + x / scale, y: centre.y + y / scale },
        zoom,
        windowNow(),
        size,
        ratio,
      );
      fake.draw();
    },
    fit() {
      calls.push(["fit"]);
      zoom = fit();
      centre = { x: size.width / 2, y: size.height / 2 };
      fake.draw();
    },
    resize(keep: KeptView) {
      calls.push(["resize", keep]);
      shown = readWindow();
      ratio = window.devicePixelRatio;
      if (keep === "fit") {
        zoom = fit();
      } else {
        zoom = clampZoom(Math.max(keep.zoom, fit()), fit());
      }
      centre = clampCentre(centre, zoom, windowNow(), size, ratio);
      fake.draw();
    },
    retry() {
      calls.push(["retry"]);
    },
    view() {
      return { zoom, centre, fit: fit() };
    },
    destroy() {
      calls.push(["destroy"]);
      destroyed = true;
    },
  };
  return fake;
}

const renderers = () => fakes.made as FakeRenderer[];
const lastRenderer = () => {
  const made = renderers();
  if (made.length === 0) throw new Error("no renderer was made");
  return made[made.length - 1];
};

// What a test reads from the placeholder canvas's fake 2D context.
interface Drawn {
  smoothing: boolean;
  quality: string;
  at: number[];
  source: unknown;
}

// A fake 2D context for every canvas: jsdom has none.
function stubCanvas() {
  const drawn = new WeakMap<HTMLCanvasElement, Drawn[]>();
  function fakeContext(canvas: HTMLCanvasElement) {
    const context = {
      imageSmoothingEnabled: true,
      imageSmoothingQuality: "low",
      clearRect: () => undefined,
      drawImage: (source: unknown, ...at: number[]) => {
        const list = drawn.get(canvas) ?? [];
        list.push({
          smoothing: context.imageSmoothingEnabled,
          quality: context.imageSmoothingQuality,
          at,
          source,
        });
        drawn.set(canvas, list);
      },
    };
    return context;
  }
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(
    function (this: HTMLCanvasElement) {
      return fakeContext(this) as unknown as CanvasRenderingContext2D;
    },
  );
  return (canvas: HTMLCanvasElement) => drawn.get(canvas) ?? [];
}

// jsdom's dialogs cannot open as modal; these act as a browser's do, but
// raise `close` at once.
function stubDialog() {
  const showModal = vi.fn(function (this: HTMLDialogElement) {
    this.setAttribute("open", "");
  });
  const close = vi.fn(function (this: HTMLDialogElement) {
    if (!this.hasAttribute("open")) return;
    this.removeAttribute("open");
    this.dispatchEvent(new Event("close"));
  });
  const prototype = HTMLDialogElement.prototype;
  const saved = {
    showModal: Object.getOwnPropertyDescriptor(prototype, "showModal"),
    close: Object.getOwnPropertyDescriptor(prototype, "close"),
  };
  Object.defineProperty(prototype, "showModal", {
    value: showModal,
    configurable: true,
    writable: true,
  });
  Object.defineProperty(prototype, "close", {
    value: close,
    configurable: true,
    writable: true,
  });
  restoreDialog = () => {
    for (const name of ["showModal", "close"] as const) {
      const descriptor = saved[name];
      if (descriptor) Object.defineProperty(prototype, name, descriptor);
      else Reflect.deleteProperty(prototype, name);
    }
  };
  return { showModal, close };
}

let restoreDialog: () => void = () => undefined;

function setWindow(width: number, height: number, ratio = 1) {
  vi.stubGlobal("innerWidth", width);
  vi.stubGlobal("innerHeight", height);
  vi.stubGlobal("devicePixelRatio", ratio);
}

type Answer = [status: number, body?: unknown];

// A body sent as this exact JSON text. Response.json would turn -0 into 0,
// and cannot write a number too large for a double, such as 1e400.
class JsonText {
  readonly text: string;
  constructor(text: string) {
    this.text = text;
  }
}

// An Asset whose one facet is a decimal written in the body as `value`.
function assetWithDecimalText(value: string) {
  const body = asset({
    facets: [
      {
        name: "test.decimal",
        label: "Decimal",
        type: "decimal",
        value: "<value>",
        unit: "",
      },
    ],
  });
  return new JsonText(JSON.stringify(body).replace('"<value>"', value));
}

const id = "0b6f3c2e-8d1a-4f7b-9c3e-2a5d6e7f8091";
const address = `/api/assets/${id}`;

// Answers each request for the Asset with the next answer in turn (the last
// one repeats). A request with no answer left fails like a network error.
function stubServer(...answers: (Answer | "network error")[]) {
  let turn = 0;
  const fetch = vi.fn((input: string) => {
    if (input !== address) {
      return Promise.reject(new TypeError(`unexpected ${input}`));
    }
    const answer = answers[Math.min(turn, answers.length - 1)];
    turn += 1;
    if (answer === "network error") {
      return Promise.reject(new TypeError("network error"));
    }
    const [status, body] = answer;
    if (body instanceof JsonText) {
      return Promise.resolve(new Response(body.text, { status }));
    }
    return Promise.resolve(
      body === undefined
        ? new Response(null, { status })
        : Response.json(body, { status }),
    );
  });
  vi.stubGlobal("fetch", fetch);
  return fetch;
}

// A request that answers only when the test says so.
function deferred() {
  let answer: (response: Response) => void = () => undefined;
  const promise = new Promise<Response>((resolve) => {
    answer = resolve;
  });
  return { promise, answer };
}

const fileSize = {
  name: "image.file-size",
  label: "File size",
  type: "count",
  value: 1234567,
  unit: "bytes",
};

const sensorTemperature = {
  name: "astro.fits.sensor-temperature",
  label: "Sensor temperature",
  type: "decimal",
  value: -9.899999618530273,
  unit: "°C",
};

function asset(overrides: Record<string, unknown> = {}) {
  return {
    asset: {
      id,
      kind: "image",
      name: "nebula.png",
      current_version_id: "7d2c9e10-1f3a-4b5c-8d6e-9f0a1b2c3d4e",
      original_url: `/api/assets/${id}/original`,
      preview_url: null,
      media_type: "image/png",
      facets: [fileSize],
      processing: "satisfied",
      processing_messages: [],
      ...overrides,
    },
  };
}

function showPage(onSessionLost = vi.fn()) {
  const view = render(
    <AssetPage id={id} onSessionLost={onSessionLost}>
      <span>nova</span>
    </AssetPage>,
  );
  return { onSessionLost, ...view };
}

const loaded = () => screen.findByRole("heading", { name: "nebula.png" });
const failedLine = "The image could not be loaded.";
// The page no longer has this line: every Asset has a Format line.
const noFactsLine = "No facts are recorded for this image.";
const terms = () => screen.getAllByRole("term").map((term) => term.textContent);
const definitions = () =>
  screen.getAllByRole("definition").map((value) => value.textContent);
// The messages under the Processing line, in order.
const messages = () =>
  screen.queryAllByRole("listitem").map((message) => message.textContent);

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.useRealTimers();
  restoreDialog();
  restoreDialog = () => undefined;
  fakes.made.length = 0;
});

describe("AssetPage", () => {
  it("says it is loading before the Asset answers", async () => {
    const fetch = vi.fn(() => new Promise<Response>(() => undefined));
    vi.stubGlobal("fetch", fetch);
    showPage();
    await screen.findByText("Loading the image…");
    expect(fetch).toHaveBeenCalledWith(address, expect.anything());
    expect(screen.queryByRole("img")).toBeNull();
    expect(screen.queryByText(noFactsLine)).toBeNull();
  });

  it("shows the image whole, its name and each fact with its digits grouped", async () => {
    stubServer([200, asset()]);
    showPage();
    await loaded();
    const image = screen.getByRole("img", { name: "nebula.png" });
    expect(image.getAttribute("src")).toBe(`/api/assets/${id}/original`);
    expect(terms()).toEqual(["Format", "File size", "Processing"]);
    expect(definitions()).toEqual(["PNG", "1,234,567 bytes", "Done"]);
    expect(screen.queryByText(noFactsLine)).toBeNull();
  });

  it("shows the image from its preview when it has one", async () => {
    stubServer([200, asset({ preview_url: `/api/assets/${id}/preview` })]);
    showPage();
    await loaded();
    const image = screen.getByRole("img", { name: "nebula.png" });
    expect(image.getAttribute("src")).toBe(`/api/assets/${id}/preview`);
  });

  it("shows a TIFF's page: its preview, then Format TIFF and its facts", async () => {
    stubServer([
      200,
      asset({
        name: "m42.tif",
        media_type: "image/tiff",
        preview_url: `/api/assets/${id}/preview`,
        facets: [
          fileSize,
          {
            name: "image.height",
            label: "Height",
            type: "count",
            value: 600,
            unit: "pixels",
          },
          {
            name: "image.width",
            label: "Width",
            type: "count",
            value: 800,
            unit: "pixels",
          },
        ],
      }),
    ]);
    showPage();
    await screen.findByRole("heading", { name: "m42.tif" });
    expect(
      screen.getByRole("img", { name: "m42.tif" }).getAttribute("src"),
    ).toBe(`/api/assets/${id}/preview`);
    expect(terms()).toEqual([
      "Format",
      "File size",
      "Height",
      "Width",
      "Processing",
    ]);
    expect(definitions()).toEqual([
      "TIFF",
      "1,234,567 bytes",
      "600 pixels",
      "800 pixels",
      "Done",
    ]);
  });

  it("shows a TIFF whose preview failed beside the broken-image line, with why processing needs attention", async () => {
    stubServer([
      200,
      asset({
        name: "cmyk.tif",
        media_type: "image/tiff",
        processing: "needs_attention",
        processing_messages: ["the TIFF image type is not supported"],
      }),
    ]);
    showPage();
    await screen.findByRole("heading", { name: "cmyk.tif" });
    fireEvent.error(screen.getByRole("img", { name: "cmyk.tif" }));
    screen.getByText("This image could not be displayed.");
    expect(terms()).toEqual(["Format", "File size", "Processing"]);
    expect(definitions()).toEqual([
      "TIFF",
      "1,234,567 bytes",
      "Needs attention",
    ]);
    expect(messages()).toEqual(["the TIFF image type is not supported"]);
  });

  it("shows the Processing line with Done under the facts for a satisfied goal", async () => {
    stubServer([200, asset({ processing: "satisfied" })]);
    showPage();
    await loaded();
    expect(terms()).toEqual(["Format", "File size", "Processing"]);
    expect(definitions()).toEqual(["PNG", "1,234,567 bytes", "Done"]);
    expect(messages()).toEqual([]);
  });

  it("shows only Format TIFF and Processing Pending for a TIFF straight after its upload", async () => {
    stubServer([
      200,
      asset({
        name: "m42.tif",
        media_type: "image/tiff",
        facets: [],
        processing: "pending",
      }),
    ]);
    showPage();
    await screen.findByRole("heading", { name: "m42.tif" });
    expect(terms()).toEqual(["Format", "Processing"]);
    expect(definitions()).toEqual(["TIFF", "Pending"]);
    expect(messages()).toEqual([]);
  });

  it.each([
    ["pending", "Pending"],
    ["running", "Running"],
    ["blocked", "Blocked"],
    ["satisfied", "Done"],
    ["needs_attention", "Needs attention"],
  ])("shows the processing state %s as %s", async (processing, word) => {
    stubServer([200, asset({ processing })]);
    showPage();
    await loaded();
    expect(terms().at(-1)).toBe("Processing");
    expect(definitions().at(-1)).toBe(word);
  });

  it("shows Blocked and no message for a blocked goal", async () => {
    stubServer([
      200,
      asset({
        processing: "blocked",
        processing_messages: ["a message for another state"],
      }),
    ]);
    const { container } = showPage();
    await loaded();
    expect(definitions().at(-1)).toBe("Blocked");
    expect(messages()).toEqual([]);
    expect(container.textContent).not.toContain("a message for another state");
  });

  it("shows each message of a goal that needs attention, in order", async () => {
    stubServer([
      200,
      asset({
        processing: "needs_attention",
        processing_messages: [
          "the JPEG header could not be read",
          "the JPEG image could not be decoded",
        ],
      }),
    ]);
    showPage();
    await loaded();
    expect(definitions().at(-1)).toBe("Needs attention");
    expect(messages()).toEqual([
      "the JPEG header could not be read",
      "the JPEG image could not be decoded",
    ]);
  });

  it("shows a message holding markup as literal text", async () => {
    stubServer([
      200,
      asset({
        processing: "needs_attention",
        processing_messages: ["<b>bold</b> <img src=x onerror=alert(1)>"],
      }),
    ]);
    const { container } = showPage();
    await loaded();
    expect(messages()).toEqual(["<b>bold</b> <img src=x onerror=alert(1)>"]);
    expect(container.querySelector("b")).toBeNull();
    expect(container.querySelectorAll("img")).toHaveLength(1);
  });

  it.each([
    ["off the API", "https://example.com/x.jpg"],
    [
      "for another Asset",
      "/api/assets/5e1d7a40-2b3c-4d5e-8f60-718293a4b5c6/preview",
    ],
    ["that is not text", 1],
  ])("shows the load failure for a preview URL %s", async (_, previewUrl) => {
    stubServer([200, asset({ preview_url: previewUrl })]);
    showPage();
    await screen.findByText(failedLine);
    screen.getByRole("button", { name: "Retry" });
    expect(screen.queryByRole("img")).toBeNull();
  });

  it("lists every fact in the order the server gives", async () => {
    stubServer([
      200,
      asset({
        facets: [
          fileSize,
          {
            name: "test.width",
            label: "Width",
            type: "count",
            value: 6000,
            unit: "px",
          },
        ],
      }),
    ]);
    showPage();
    await loaded();
    expect(terms()).toEqual(["Format", "File size", "Width", "Processing"]);
    expect(definitions()).toEqual([
      "PNG",
      "1,234,567 bytes",
      "6,000 px",
      "Done",
    ]);
  });

  it("lists the Format line, then the three facets of a new PNG in the server's order", async () => {
    stubServer([
      200,
      asset({
        facets: [
          fileSize,
          {
            name: "image.height",
            label: "Height",
            type: "count",
            value: 2160,
            unit: "pixels",
          },
          {
            name: "image.width",
            label: "Width",
            type: "count",
            value: 4096,
            unit: "pixels",
          },
        ],
      }),
    ]);
    showPage();
    await loaded();
    expect(terms()).toEqual([
      "Format",
      "File size",
      "Height",
      "Width",
      "Processing",
    ]);
    const values = screen.getAllByRole("definition");
    expect(values.map((value) => value.textContent)).toEqual([
      "PNG",
      "1,234,567 bytes",
      "2,160 pixels",
      "4,096 pixels",
      "Done",
    ]);
    expect(values.map((value) => value.tagName)).toEqual([
      "DD",
      "DD",
      "DD",
      "DD",
      "DD",
    ]);
  });

  it("shows a count with no unit without a trailing space", async () => {
    stubServer([
      200,
      asset({ facets: [{ ...fileSize, value: 12, unit: "" }] }),
    ]);
    showPage();
    await loaded();
    expect(definitions()).toEqual(["PNG", "12", "Done"]);
  });

  it.each([
    ["image/png", "PNG"],
    ["image/jpeg", "JPEG"],
    ["image/x-test", "image/x-test"],
  ])("shows the media type %s as the Format %s", async (mediaType, format) => {
    stubServer([200, asset({ media_type: mediaType })]);
    showPage();
    await loaded();
    expect(terms()[0]).toBe("Format");
    expect(definitions()[0]).toBe(format);
  });

  it("shows markup in a media type as text", async () => {
    stubServer([200, asset({ media_type: "<i>image/png</i>" })]);
    const { container } = showPage();
    await loaded();
    expect(definitions()[0]).toBe("<i>image/png</i>");
    expect(container.querySelector("i")).toBeNull();
  });

  it("shows only the Format line and the file size, then Needs attention and its message, when the header was not read", async () => {
    stubServer([
      200,
      asset({
        processing: "needs_attention",
        processing_messages: ["the PNG header could not be read"],
      }),
    ]);
    const { container } = showPage();
    await loaded();
    fireEvent.error(screen.getByRole("img", { name: "nebula.png" }));
    await screen.findByText("This image could not be displayed.");
    expect(terms()).toEqual(["Format", "File size", "Processing"]);
    expect(definitions()).toEqual([
      "PNG",
      "1,234,567 bytes",
      "Needs attention",
    ]);
    expect(messages()).toEqual(["the PNG header could not be read"]);
    expect(screen.queryByText(noFactsLine)).toBeNull();
    expect(container.textContent).not.toMatch(
      /image\.header|operator|\brun\b/i,
    );
  });

  it("shows no provenance", async () => {
    stubServer([200, asset()]);
    const { container } = showPage();
    await loaded();
    expect(container.textContent).not.toMatch(/image\.file-size|measure|run/);
  });

  it("puts the account's items and a Library link in the page", async () => {
    stubServer([200, asset()]);
    showPage();
    await loaded();
    expect(screen.getByText("nova")).toBeTruthy();
    expect(
      screen.getByRole("link", { name: "Library" }).getAttribute("href"),
    ).toBe("/");
  });

  it("shows only the Format line when the server returns no facets", async () => {
    stubServer([200, asset({ media_type: "image/jpeg", facets: [] })]);
    showPage();
    await loaded();
    expect(screen.getByRole("img", { name: "nebula.png" })).toBeTruthy();
    expect(terms()).toEqual(["Format", "Processing"]);
    expect(definitions()).toEqual(["JPEG", "Done"]);
    expect(screen.queryByText(noFactsLine)).toBeNull();
  });

  it("shows markup in a name or a label as text", async () => {
    stubServer([
      200,
      asset({
        name: "<b>bold</b>.png",
        facets: [{ ...fileSize, label: "<i>File</i> size" }],
      }),
    ]);
    const { container } = showPage();
    await screen.findByRole("heading", { name: "<b>bold</b>.png" });
    expect(terms()).toEqual(["Format", "<i>File</i> size", "Processing"]);
    expect(container.querySelector("b, i")).toBeNull();
  });

  // asset-page "A frame's format".
  it("names image/fits as FITS", async () => {
    stubServer([
      200,
      asset({
        media_type: "image/fits",
        preview_url: `/api/assets/${id}/preview`,
      }),
    ]);
    showPage();
    await loaded();
    expect(definitions()[0]).toBe("FITS");
  });

  // asset-page "A frame's page".
  it("shows No preview yet. for a frame with no preview, with its name and facts", async () => {
    stubServer([
      200,
      asset({
        name: "m42.fits",
        media_type: "image/fits",
        facets: [
          { ...fileSize, value: 5760 },
          {
            name: "image.height",
            label: "Height",
            type: "count",
            value: 8,
            unit: "pixels",
          },
          {
            name: "image.width",
            label: "Width",
            type: "count",
            value: 8,
            unit: "pixels",
          },
        ],
      }),
    ]);
    showPage();
    await screen.findByRole("heading", { name: "m42.fits" });
    screen.getByText("No preview yet.");
    expect(terms()).toEqual([
      "Format",
      "File size",
      "Height",
      "Width",
      "Processing",
    ]);
    expect(definitions()).toEqual([
      "FITS",
      "5,760 bytes",
      "8 pixels",
      "8 pixels",
      "Done",
    ]);
    expect(screen.queryByRole("img")).toBeNull();
    expect(document.querySelector("[src]")).toBeNull();
    expect(screen.queryByRole("button", { name: "Expand" })).toBeNull();
  });

  // asset-page "A frame that has a preview".
  it("shows a frame's preview when it has one", async () => {
    stubServer([
      200,
      asset({
        name: "m42.fits",
        media_type: "image/fits",
        preview_url: `/api/assets/${id}/preview`,
      }),
    ]);
    showPage();
    await screen.findByRole("heading", { name: "m42.fits" });
    expect(
      screen.getByRole("img", { name: "m42.fits" }).getAttribute("src"),
    ).toBe(`/api/assets/${id}/preview`);
    expect(screen.queryByText("No preview yet.")).toBeNull();
  });

  // asset-page "A TIFF with no preview still loads its original".
  it("loads the original of a TIFF with no preview", async () => {
    stubServer([200, asset({ name: "m42.tif", media_type: "image/tiff" })]);
    showPage();
    await screen.findByRole("heading", { name: "m42.tif" });
    expect(
      screen.getByRole("img", { name: "m42.tif" }).getAttribute("src"),
    ).toBe(`/api/assets/${id}/original`);
    expect(screen.queryByText("No preview yet.")).toBeNull();
  });

  it("keeps the name and facts when the image cannot display", async () => {
    stubServer([200, asset()]);
    showPage();
    await loaded();
    fireEvent.error(screen.getByRole("img", { name: "nebula.png" }));
    await screen.findByText("This image could not be displayed.");
    expect(screen.queryByRole("img")).toBeNull();
    expect(screen.getByRole("heading", { name: "nebula.png" })).toBeTruthy();
    expect(definitions()).toEqual(["PNG", "1,234,567 bytes", "Done"]);
  });

  it("says an Asset that does not exist is not in the library, with a Library link", async () => {
    stubServer([404]);
    showPage();
    const line = await screen.findByText("This image is not in the library.", {
      exact: false,
    });
    expect(
      within(line).getByRole("link", { name: "Library" }).getAttribute("href"),
    ).toBe("/");
    expect(screen.queryByRole("button", { name: "Retry" })).toBeNull();
    expect(screen.queryByText(noFactsLine)).toBeNull();
  });

  it("calls onSessionLost when the server says the session has ended", async () => {
    stubServer([401]);
    const { onSessionLost } = showPage();
    await waitFor(() => {
      expect(onSessionLost).toHaveBeenCalledTimes(1);
    });
    expect(screen.queryByText(failedLine)).toBeNull();
  });

  const failures: [string, Answer | "network error"][] = [
    ["a 503", [503, { error: "the library is unavailable" }]],
    ["a network error", "network error"],
    ["a body that is not JSON", [200]],
    ["a body with no asset", [200, { assets: [] }]],
    ["another Asset's id", [200, asset({ id: "another" })]],
    [
      "an original elsewhere",
      [200, asset({ original_url: "https://example.com/nebula.png" })],
    ],
    ["a name that is not text", [200, asset({ name: 7 })]],
    ["no facets", [200, asset({ facets: undefined })]],
    [
      "a facet with no label",
      [200, asset({ facets: [{ ...fileSize, label: null }] })],
    ],
    [
      "a facet with no unit",
      [200, asset({ facets: [{ ...fileSize, unit: 1 }] })],
    ],
    [
      "a facet with no name",
      [200, asset({ facets: [{ ...fileSize, name: undefined }] })],
    ],
    [
      "a negative value",
      [200, asset({ facets: [{ ...fileSize, value: -1 }] })],
    ],
    [
      "a fractional value",
      [200, asset({ facets: [{ ...fileSize, value: 1.5 }] })],
    ],
    [
      "a value past the largest safe integer",
      [200, asset({ facets: [{ ...fileSize, value: 9007199254740992 }] })],
    ],
    [
      "a value given as text",
      [200, asset({ facets: [{ ...fileSize, value: "12" }] })],
    ],
    [
      "a value of true",
      [200, asset({ facets: [{ ...fileSize, value: true }] })],
    ],
    ["a null value", [200, asset({ facets: [{ ...fileSize, value: null }] })]],
    [
      "a facet with no type",
      [200, asset({ facets: [{ ...fileSize, type: undefined }] })],
    ],
    [
      "a count of 0.5",
      [200, asset({ facets: [{ ...fileSize, type: "count", value: 0.5 }] })],
    ],
    [
      "a count of -1",
      [200, asset({ facets: [{ ...fileSize, type: "count", value: -1 }] })],
    ],
    [
      "a decimal given as text",
      [
        200,
        asset({ facets: [{ ...fileSize, type: "decimal", value: "0.5" }] }),
      ],
    ],
    [
      "a decimal of 1e400, past the largest double",
      [200, assetWithDecimalText("1e400")],
    ],
    [
      "a decimal of -1e400, past the most negative double",
      [200, assetWithDecimalText("-1e400")],
    ],
    [
      "a facet type that names an object property",
      [200, asset({ facets: [{ ...fileSize, type: "constructor" }] })],
    ],
    ["no media type", [200, asset({ media_type: undefined })]],
    ["an empty media type", [200, asset({ media_type: "" })]],
    ["a media type that is not text", [200, asset({ media_type: 7 })]],
    [
      "a processing state the page does not know",
      [200, asset({ processing: "finished" })],
    ],
    [
      "a processing state that names an object property",
      [200, asset({ processing: "constructor" })],
    ],
    ["no processing state", [200, asset({ processing: undefined })]],
    [
      "no processing messages",
      [200, asset({ processing_messages: undefined })],
    ],
    [
      "processing messages that are text, not a list",
      [
        200,
        asset({ processing_messages: "the TIFF image type is not supported" }),
      ],
    ],
    [
      "a processing message that is not text",
      [
        200,
        asset({
          processing: "needs_attention",
          processing_messages: ["the TIFF image type is not supported", 7],
        }),
      ],
    ],
  ];

  it.each(failures)(
    "says the image could not be loaded after %s, and Retry asks again",
    async (_, failure) => {
      const fetch = stubServer(failure, [200, asset()]);
      showPage();
      await screen.findByText(failedLine, { exact: false });
      expect(screen.queryByText(noFactsLine)).toBeNull();
      expect(screen.queryByRole("term")).toBeNull();
      expect(screen.queryByRole("img")).toBeNull();
      expect(screen.queryByRole("heading", { name: "nebula.png" })).toBeNull();
      fireEvent.click(screen.getByRole("button", { name: "Retry" }));
      await loaded();
      expect(fetch).toHaveBeenCalledTimes(2);
    },
  );

  // asset-page "The asset page checks each facet's type".
  it("says the image could not be loaded after a facet type the page does not know, and Retry asks again", async () => {
    const validText = asset({
      facets: [
        {
          name: "astro.fits.filter",
          label: "Filter",
          type: "text",
          value: "Ha",
          unit: "",
        },
      ],
    });
    const fetch = stubServer(
      [200, asset({ facets: [{ ...fileSize, type: "boolean", value: true }] })],
      [200, validText],
    );
    showPage();
    await screen.findByText(failedLine, { exact: false });
    expect(screen.queryByRole("term")).toBeNull();
    expect(screen.queryByRole("img")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    await loaded();
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(terms()).toEqual(["Format", "Filter", "Processing"]);
    expect(definitions()).toEqual(["PNG", "Ha", "Done"]);
  });

  it.each([
    ["the number 42", 42],
    ["null", null],
  ])(
    "says the image could not be loaded for a text facet whose value is %s",
    async (_, badValue) => {
      const validText = asset({
        facets: [
          {
            name: "astro.fits.filter",
            label: "Filter",
            type: "text",
            value: "Ha",
            unit: "",
          },
        ],
      });
      const fetch = stubServer(
        [
          200,
          asset({
            facets: [
              {
                name: "astro.fits.filter",
                label: "Filter",
                type: "text",
                value: badValue,
                unit: "",
              },
            ],
          }),
        ],
        [200, validText],
      );
      showPage();
      await screen.findByText(failedLine, { exact: false });
      expect(screen.queryByRole("term")).toBeNull();
      fireEvent.click(screen.getByRole("button", { name: "Retry" }));
      await loaded();
      expect(fetch).toHaveBeenCalledTimes(2);
      expect(definitions()).toEqual(["PNG", "Ha", "Done"]);
    },
  );

  it("loads a negative decimal", async () => {
    stubServer([
      200,
      asset({
        facets: [
          {
            name: "test.temperature",
            label: "Temperature",
            type: "decimal",
            value: -9.9,
            unit: "",
          },
        ],
      }),
    ]);
    showPage();
    await loaded();
    expect(terms()).toEqual(["Format", "Temperature", "Processing"]);
    expect(definitions()).toEqual(["PNG", "-9.9", "Done"]);
  });

  // asset-page "The asset page formats each value by its type" and "The
  // asset page keeps extreme decimals short".
  it.each([
    [0.5, "0.5"],
    [0.00005, "0.00005"],
    [1234.5, "1,234.5"],
    [300.25, "300.25"],
    [123456.7, "123,457"],
    [1e300, "1E300"],
    [5e-324, "5E-324"],
    [1.5e-7, "1.5E-7"],
  ])("shows the decimal %s as %s", async (value, shown) => {
    stubServer([
      200,
      asset({
        facets: [
          {
            name: "test.decimal",
            label: "Decimal",
            type: "decimal",
            value,
            unit: "",
          },
        ],
      }),
    ]);
    showPage();
    await loaded();
    expect(definitions()).toEqual(["PNG", shown, "Done"]);
  });

  it("shows a decimal of -0 from the server as 0", async () => {
    stubServer([200, assetWithDecimalText("-0")]);
    showPage();
    await loaded();
    expect(definitions()).toEqual(["PNG", "0", "Done"]);
  });

  it("shows a long sensor reading to 6 significant digits", async () => {
    stubServer([
      200,
      asset({
        name: "light.fits",
        media_type: "image/fits",
        facets: [sensorTemperature],
      }),
    ]);
    showPage();
    await screen.findByRole("heading", { name: "light.fits" });
    expect(terms()).toEqual(["Format", "Sensor temperature", "Processing"]);
    expect(definitions()).toEqual(["FITS", "-9.9 °C", "Done"]);
  });

  // asset-page "A frame's exposure facts".
  it("shows a frame's exposure facts in the server's order", async () => {
    stubServer([
      200,
      asset({
        name: "light.fits",
        media_type: "image/fits",
        facets: [
          {
            name: "astro.fits.exposure-time",
            label: "Exposure time",
            type: "decimal",
            value: 300,
            unit: "seconds",
          },
          {
            name: "astro.fits.gain",
            label: "Gain",
            type: "decimal",
            value: 100,
            unit: "",
          },
          {
            name: "astro.fits.offset",
            label: "Offset",
            type: "decimal",
            value: 50,
            unit: "",
          },
          sensorTemperature,
          { ...fileSize, value: 5760 },
          {
            name: "image.height",
            label: "Height",
            type: "count",
            value: 8,
            unit: "pixels",
          },
          {
            name: "image.width",
            label: "Width",
            type: "count",
            value: 8,
            unit: "pixels",
          },
        ],
      }),
    ]);
    showPage();
    await screen.findByRole("heading", { name: "light.fits" });
    expect(terms()).toEqual([
      "Format",
      "Exposure time",
      "Gain",
      "Offset",
      "Sensor temperature",
      "File size",
      "Height",
      "Width",
      "Processing",
    ]);
    expect(definitions()).toEqual([
      "FITS",
      "300 seconds",
      "100",
      "50",
      "-9.9 °C",
      "5,760 bytes",
      "8 pixels",
      "8 pixels",
      "Done",
    ]);
  });

  // asset-page "A frame's capture facts".
  it("shows a frame's capture facts in the server's order", async () => {
    stubServer([
      200,
      asset({
        name: "light.fits",
        media_type: "image/fits",
        facets: [
          {
            name: "astro.fits.camera",
            label: "Camera",
            type: "text",
            value: "ZWO ASI2600MM Pro",
            unit: "",
          },
          {
            name: "astro.fits.capture-time",
            label: "Capture time",
            type: "timestamp",
            value: "2026-12-19T21:04:33.120Z",
            unit: "",
          },
          {
            name: "astro.fits.filter",
            label: "Filter",
            type: "text",
            value: "Ha",
            unit: "",
          },
          {
            name: "astro.fits.frame-type",
            label: "Frame type",
            type: "text",
            value: "Light Frame",
            unit: "",
          },
          {
            name: "astro.fits.object",
            label: "Object",
            type: "text",
            value: "M 31",
            unit: "",
          },
          { ...fileSize, value: 5760 },
          {
            name: "image.height",
            label: "Height",
            type: "count",
            value: 8,
            unit: "pixels",
          },
          {
            name: "image.width",
            label: "Width",
            type: "count",
            value: 8,
            unit: "pixels",
          },
        ],
      }),
    ]);
    showPage();
    await screen.findByRole("heading", { name: "light.fits" });
    expect(terms()).toEqual([
      "Format",
      "Camera",
      "Capture time",
      "Filter",
      "Frame type",
      "Object",
      "File size",
      "Height",
      "Width",
      "Processing",
    ]);
    expect(definitions()).toEqual([
      "FITS",
      "ZWO ASI2600MM Pro",
      "2026-12-19 21:04:33 UTC",
      "Ha",
      "Light Frame",
      "M 31",
      "5,760 bytes",
      "8 pixels",
      "8 pixels",
      "Done",
    ]);
    expect(declarations(assetPageCss, ".asset-fact dd")).toMatchObject({
      "font-family": "var(--sr-font-family-mono)",
    });
  });

  // asset-page "The asset page shows a text value as written".
  it("shows a text value with its spaces kept", async () => {
    stubServer([
      200,
      asset({
        name: "light.fits",
        media_type: "image/fits",
        facets: [
          {
            name: "astro.fits.object",
            label: "Object",
            type: "text",
            value: "NGC  7000",
            unit: "",
          },
        ],
      }),
    ]);
    showPage();
    await screen.findByRole("heading", { name: "light.fits" });
    expect(terms()).toEqual(["Format", "Object", "Processing"]);
    expect(definitions()).toEqual(["FITS", "NGC  7000", "Done"]);
    expect(declarations(assetPageCss, ".asset-fact dd")).toMatchObject({
      "white-space": "pre-wrap",
    });
  });

  it("shows a text value holding markup as literal text", async () => {
    stubServer([
      200,
      asset({
        name: "light.fits",
        media_type: "image/fits",
        facets: [
          {
            name: "astro.fits.object",
            label: "Object",
            type: "text",
            value: "<b>M 31</b>",
            unit: "",
          },
        ],
      }),
    ]);
    const { container } = showPage();
    await screen.findByRole("heading", { name: "light.fits" });
    expect(terms()).toEqual(["Format", "Object", "Processing"]);
    expect(definitions()).toEqual(["FITS", "<b>M 31</b>", "Done"]);
    expect(container.querySelector("b")).toBeNull();
  });

  it("shows a 256-character text value and wraps it at any character", async () => {
    const longObject = "M".repeat(256);
    stubServer([
      200,
      asset({
        name: "light.fits",
        media_type: "image/fits",
        facets: [
          {
            name: "astro.fits.object",
            label: "Object",
            type: "text",
            value: longObject,
            unit: "",
          },
        ],
      }),
    ]);
    showPage();
    await screen.findByRole("heading", { name: "light.fits" });
    expect(terms()).toEqual(["Format", "Object", "Processing"]);
    expect(definitions()).toEqual(["FITS", longObject, "Done"]);
    expect(declarations(assetPageCss, ".asset-fact dd")).toMatchObject({
      "white-space": "pre-wrap",
      "overflow-wrap": "anywhere",
    });
    expect(declarations(assetPageCss, ".asset-details")).toMatchObject({
      "min-width": "0",
    });
  });

  // asset-page "The asset page shows a timestamp in UTC to the second".
  it.each([
    ["2026-12-19T21:04:33.999Z", "2026-12-19 21:04:33 UTC"],
    ["2026-12-19T21:04:33.000Z", "2026-12-19 21:04:33 UTC"],
    ["0001-01-01T00:00:00.000Z", "0001-01-01 00:00:00 UTC"],
  ])("shows the timestamp %s as %s", async (value, shown) => {
    stubServer([
      200,
      asset({
        name: "light.fits",
        media_type: "image/fits",
        facets: [
          {
            name: "astro.fits.capture-time",
            label: "Capture time",
            type: "timestamp",
            value,
            unit: "",
          },
        ],
      }),
    ]);
    showPage();
    await screen.findByRole("heading", { name: "light.fits" });
    expect(terms()).toEqual(["Format", "Capture time", "Processing"]);
    expect(definitions()).toEqual(["FITS", shown, "Done"]);
  });

  // asset-page "The asset page accepts a timestamp only as UTC text".
  it.each([
    ["the number 1766178273120", 1766178273120],
    ["a space-separated string", "2026-12-19 21:04:33"],
    ["an offset timestamp", "2026-12-19T21:04:33.120+01:00"],
    ["a timestamp without Z", "2026-12-19T21:04:33.120"],
    ["a date that does not exist", "2026-02-30T21:04:33.000Z"],
    ["year 0000", "0000-01-01T00:00:00Z"],
    ["a leap second", "2026-12-19T23:59:60Z"],
    ["a non-leap century Feb 29", "2100-02-29T00:00:00Z"],
    ["a trailing dot with no digits", "2026-12-19T21:04:33.Z"],
  ])(
    "says the image could not be loaded for a timestamp with %s",
    async (_, badValue) => {
      const validTimestamp = asset({
        facets: [
          {
            name: "astro.fits.capture-time",
            label: "Capture time",
            type: "timestamp",
            value: "2026-12-19T21:04:33.120Z",
            unit: "",
          },
        ],
      });
      const fetch = stubServer(
        [
          200,
          asset({
            facets: [
              {
                name: "astro.fits.capture-time",
                label: "Capture time",
                type: "timestamp",
                value: badValue,
                unit: "",
              },
            ],
          }),
        ],
        [200, validTimestamp],
      );
      showPage();
      await screen.findByText(failedLine, { exact: false });
      expect(screen.queryByRole("term")).toBeNull();
      fireEvent.click(screen.getByRole("button", { name: "Retry" }));
      await loaded();
      expect(fetch).toHaveBeenCalledTimes(2);
      expect(definitions()).toEqual(["PNG", "2026-12-19 21:04:33 UTC", "Done"]);
    },
  );

  it("accepts timestamps with or without a fraction of a second", async () => {
    stubServer([
      200,
      asset({
        facets: [
          {
            name: "astro.fits.capture-time",
            label: "Capture time",
            type: "timestamp",
            value: "2026-12-19T21:04:33.120Z",
            unit: "",
          },
          {
            name: "test.whole-second",
            label: "Whole second",
            type: "timestamp",
            value: "2026-12-19T21:04:33Z",
            unit: "",
          },
          {
            name: "test.leap-day",
            label: "Leap day",
            type: "timestamp",
            value: "2024-02-29T00:00:00.5Z",
            unit: "",
          },
          {
            name: "test.last-year",
            label: "Last year",
            type: "timestamp",
            value: "9999-12-31T23:59:59.999999Z",
            unit: "",
          },
        ],
      }),
    ]);
    showPage();
    await loaded();
    expect(terms()).toEqual([
      "Format",
      "Capture time",
      "Whole second",
      "Leap day",
      "Last year",
      "Processing",
    ]);
    expect(definitions()).toEqual([
      "PNG",
      "2026-12-19 21:04:33 UTC",
      "2026-12-19 21:04:33 UTC",
      "2024-02-29 00:00:00 UTC",
      "9999-12-31 23:59:59 UTC",
      "Done",
    ]);
  });

  it("stores the largest count and shows it grouped", async () => {
    stubServer([
      200,
      asset({ facets: [{ ...fileSize, value: 9007199254740991 }] }),
    ]);
    showPage();
    await loaded();
    expect(definitions()).toEqual([
      "PNG",
      "9,007,199,254,740,991 bytes",
      "Done",
    ]);
  });

  it("shows nothing from an answer that arrives after the page goes away", async () => {
    const pending = deferred();
    const fetch = vi.fn((_: string, init?: RequestInit) => {
      init?.signal?.addEventListener("abort", () => undefined);
      return pending.promise;
    });
    vi.stubGlobal("fetch", fetch);
    const { onSessionLost, unmount } = showPage();
    await screen.findByText("Loading the image…");
    const signal = fetch.mock.calls[0][1]?.signal;
    unmount();
    expect(signal?.aborted).toBe(true);
    await act(async () => {
      pending.answer(new Response(null, { status: 401 }));
      await pending.promise;
    });
    expect(onSessionLost).not.toHaveBeenCalled();
  });
});

// Opens the asset page of `nebula.png` and has its image load at the given
// natural size.
async function loadedImage(width = 4096, height = 2160) {
  const fetch = stubServer([200, asset()]);
  showPage();
  await loaded();
  const image = screen.getByRole("img", { name: "nebula.png" });
  if (!(image instanceof HTMLImageElement)) throw new Error("not an <img>");
  Object.defineProperty(image, "naturalWidth", { value: width });
  Object.defineProperty(image, "naturalHeight", { value: height });
  fireEvent.load(image);
  return { fetch, image };
}

const expandButton = () => screen.getByRole("button", { name: "Expand" });
const viewer = () => screen.getByRole("dialog", { name: "nebula.png" });
const placeholder = () =>
  viewer().querySelector<HTMLCanvasElement>(".image-viewer-placeholder");
const readout = () => viewer().querySelector(".viewer-zoom")?.textContent;

describe("The image viewer", () => {
  let drawnOn: (canvas: HTMLCanvasElement) => Drawn[];
  let dialog: ReturnType<typeof stubDialog>;

  beforeEach(() => {
    setWindow(1440, 900);
    drawnOn = stubCanvas();
    dialog = stubDialog();
  });

  describe("Expand", () => {
    it("shows Expand only once the image has loaded", async () => {
      stubServer([200, asset()]);
      showPage();
      await loaded();
      expect(screen.queryByRole("button", { name: "Expand" })).toBeNull();
      const image = screen.getByRole("img", { name: "nebula.png" });
      Object.defineProperty(image, "naturalWidth", { value: 4096 });
      Object.defineProperty(image, "naturalHeight", { value: 2160 });
      fireEvent.load(image);
      expect(expandButton()).toBeTruthy();
    });

    it("shows no Expand for an image that cannot display, and its message does nothing", async () => {
      stubServer([200, asset()]);
      showPage();
      await loaded();
      fireEvent.error(screen.getByRole("img", { name: "nebula.png" }));
      const message = await screen.findByText(
        "This image could not be displayed.",
      );
      fireEvent.click(message);
      expect(screen.queryByRole("button", { name: "Expand" })).toBeNull();
      expect(dialog.showModal).not.toHaveBeenCalled();
      expect(renderers()).toEqual([]);
    });

    it("does not zoom the collapsed image with the wheel", async () => {
      const { image } = await loadedImage();
      fireEvent.wheel(image, { deltaY: -100 });
      expect(dialog.showModal).not.toHaveBeenCalled();
      expect(renderers()).toEqual([]);
      expect(screen.queryByText(/%$/)).toBeNull();
    });

    it("expands with the button at fit, over the whole window, with the same <img>", async () => {
      const { image } = await loadedImage();
      const path = window.location.pathname;
      fireEvent.click(expandButton());
      expect(dialog.showModal).toHaveBeenCalledTimes(1);
      expect(viewer().hasAttribute("open")).toBe(true);
      expect(renderers()).toHaveLength(1);
      expect(lastRenderer().image).toBe(image);
      expect(viewer().contains(lastRenderer().container)).toBe(true);
      // 1,440 ÷ 4,096 is below 900 ÷ 2,160: the image is 1,440 CSS pixels
      // wide at fit, 35%.
      expect(readout()).toBe("35%");
      expect(window.location.pathname).toBe(path);
    });

    it("expands when the image is clicked", async () => {
      const { image } = await loadedImage();
      fireEvent.click(image);
      expect(dialog.showModal).toHaveBeenCalledTimes(1);
      expect(lastRenderer().image).toBe(image);
      expect(readout()).toBe("35%");
    });

    it("opens a small image at 100%, centred", async () => {
      await loadedImage(800, 600);
      fireEvent.click(expandButton());
      expect(readout()).toBe("100%");
      const canvas = placeholder();
      if (!canvas) throw new Error("no placeholder");
      // Centred in 1,440 by 900, not smoothed at 100%.
      expect(drawnOn(canvas).at(-1)).toMatchObject({
        smoothing: false,
        at: [320, 150, 800, 600],
      });
    });
  });

  describe("The placeholder", () => {
    it("draws the <img> at fit, in device pixels, before the dialog opens", async () => {
      setWindow(1440, 900, 2);
      const { image } = await loadedImage();
      let drawnBeforeOpen = 0;
      dialog.showModal.mockImplementation(function (this: HTMLDialogElement) {
        const canvas = this.querySelector<HTMLCanvasElement>(
          ".image-viewer-placeholder",
        );
        drawnBeforeOpen = canvas ? drawnOn(canvas).length : 0;
        this.setAttribute("open", "");
      });
      fireEvent.click(expandButton());
      expect(drawnBeforeOpen).toBe(1);
      const canvas = placeholder();
      if (!canvas) throw new Error("no placeholder");
      expect([canvas.width, canvas.height]).toEqual([2880, 1800]);
      // Fit at ratio 2 is 2,880 ÷ 4,096: 4,096 by 2,160 image pixels on
      // 2,880 by 1,518.75 device pixels, centred vertically.
      expect(drawnOn(canvas)).toEqual([
        {
          smoothing: true,
          quality: "high",
          at: [0, (1800 - 1518.75) / 2, 2880, 1518.75],
          source: image,
        },
      ]);
    });

    it("stays until the renderer reports ready", async () => {
      await loadedImage();
      fireEvent.click(expandButton());
      act(() => {
        lastRenderer().draw(false);
      });
      expect(placeholder()).not.toBeNull();
      act(() => {
        lastRenderer().draw(true);
        lastRenderer().report({ type: "ready" });
      });
      expect(placeholder()).toBeNull();
    });

    it("is drawn again at the new fit when the window is resized while it shows", async () => {
      setWindow(800, 600, 1.5);
      const { image } = await loadedImage(1600, 1200);
      fireEvent.click(expandButton());
      setWindow(600, 600, 1.5);
      fireEvent(window, new Event("resize"));
      const canvas = placeholder();
      if (!canvas) throw new Error("no placeholder");
      expect([canvas.width, canvas.height]).toEqual([900, 900]);
      // The new fit is 900 ÷ 1,600: 900 by 675 device pixels, centred.
      expect(drawnOn(canvas).at(-1)).toEqual({
        smoothing: true,
        quality: "high",
        at: [0, (900 - 675) / 2, 900, 675],
        source: image,
      });
      expect(lastRenderer().calls.at(-1)).toEqual(["resize", "fit"]);
    });

    it("shows the renderer's view until ready, so a zoom before ready shows", async () => {
      setWindow(800, 600, 1.5);
      const { image } = await loadedImage(1600, 1200);
      fireEvent.click(expandButton());
      const canvas = placeholder();
      if (!canvas) throw new Error("no placeholder");
      const before = drawnOn(canvas).length;
      act(() => {
        lastRenderer().draw(false);
      });
      // A frame at fit draws nothing new.
      expect(drawnOn(canvas)).toHaveLength(before);
      fireEvent.keyDown(document.body, { key: "1" });
      expect(placeholder()).toBe(canvas);
      // 100% at ratio 1.5, centred: 1,600 by 1,200 device pixels in a
      // window of 1,200 by 900, smoothed while full resolution loads.
      expect(drawnOn(canvas).at(-1)).toEqual({
        smoothing: true,
        quality: "high",
        at: [-200, -150, 1600, 1200],
        source: image,
      });
    });
  });

  describe("The wheel", () => {
    it("does not scroll the page over the viewer's controls", async () => {
      await loadedImage();
      fireEvent.click(expandButton());
      const over = viewer().querySelector(".viewer-zoom");
      if (!over) throw new Error("no zoom readout");
      const wheel = new WheelEvent("wheel", {
        deltaY: 100,
        bubbles: true,
        cancelable: true,
      });
      over.dispatchEvent(wheel);
      expect(wheel.defaultPrevented).toBe(true);
    });
  });

  describe("Collapsing and focus", () => {
    const collapseButton = () =>
      within(viewer()).getByRole("button", { name: "Collapse" });
    const fitButton = () =>
      within(viewer()).getByRole("button", { name: "Fit" });
    const tab = (shiftKey = false) =>
      fireEvent.keyDown(document.activeElement ?? document.body, {
        key: "Tab",
        shiftKey,
      });

    function expectCollapsed() {
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(lastRenderer().calls.at(-1)).toEqual(["destroy"]);
      expect(screen.getByRole("heading", { name: "nebula.png" })).toBeTruthy();
      expect(terms()).toEqual(["Format", "File size", "Processing"]);
      expect(document.activeElement).toBe(expandButton());
    }

    it("moves focus to Collapse on expand", async () => {
      await loadedImage();
      fireEvent.click(expandButton());
      expect(document.activeElement).toBe(collapseButton());
    });

    it("collapses with Collapse, with focus on Expand", async () => {
      await loadedImage();
      fireEvent.click(expandButton());
      fireEvent.click(collapseButton());
      expect(dialog.close).toHaveBeenCalled();
      expectCollapsed();
    });

    it("collapses with Escape, the dialog's cancel, with focus on Expand", async () => {
      await loadedImage();
      fireEvent.click(expandButton());
      const cancel = new Event("cancel", { cancelable: true });
      act(() => {
        viewer().dispatchEvent(cancel);
      });
      expect(cancel.defaultPrevented).toBe(true);
      expectCollapsed();
    });

    it("collapses when the browser closes the dialog itself", async () => {
      await loadedImage();
      fireEvent.click(expandButton());
      const open = viewer();
      if (!(open instanceof HTMLDialogElement)) throw new Error("no dialog");
      act(() => {
        open.close();
      });
      expectCollapsed();
    });

    it("returns focus to Expand after expanding by clicking the image", async () => {
      const { image } = await loadedImage();
      fireEvent.click(image);
      fireEvent.click(collapseButton());
      expectCollapsed();
    });

    it("opens at fit again after zooming in and collapsing", async () => {
      await loadedImage();
      fireEvent.click(expandButton());
      act(() => {
        lastRenderer().zoomTo(4);
      });
      expect(readout()).toBe("400%");
      fireEvent.click(collapseButton());
      fireEvent.click(expandButton());
      expect(renderers()).toHaveLength(2);
      expect(readout()).toBe("35%");
      expect(lastRenderer().view().zoom).toBe(lastRenderer().view().fit);
    });

    it("writes nothing about the view to the address, history or storage", async () => {
      await loadedImage();
      const before = {
        href: window.location.href,
        length: window.history.length,
        state: window.history.state as unknown,
        local: window.localStorage.length,
        session: window.sessionStorage.length,
      };
      fireEvent.click(expandButton());
      act(() => {
        lastRenderer().zoomTo(2, { x: 100, y: 100 });
      });
      fireEvent.click(collapseButton());
      expect({
        href: window.location.href,
        length: window.history.length,
        state: window.history.state as unknown,
        local: window.localStorage.length,
        session: window.sessionStorage.length,
      }).toEqual(before);
    });

    it("keeps Tab and Shift+Tab on Collapse and Fit, wrapping", async () => {
      await loadedImage();
      fireEvent.click(expandButton());
      tab();
      expect(document.activeElement).toBe(fitButton());
      tab();
      expect(document.activeElement).toBe(collapseButton());
      tab(true);
      expect(document.activeElement).toBe(fitButton());
      tab(true);
      expect(document.activeElement).toBe(collapseButton());
    });

    it("takes every Tab: the key does not reach the browser", async () => {
      await loadedImage();
      fireEvent.click(expandButton());
      expect(
        fireEvent.keyDown(collapseButton(), { key: "Tab", shiftKey: true }),
      ).toBe(false);
      expect(fireEvent.keyDown(fitButton(), { key: "Tab" })).toBe(false);
    });

    it("moves Tab to the first button and Shift+Tab to the last from the body", async () => {
      await loadedImage();
      fireEvent.click(expandButton());
      collapseButton().blur();
      expect(document.activeElement).toBe(document.body);
      fireEvent.keyDown(document.body, { key: "Tab" });
      expect(document.activeElement).toBe(collapseButton());
      collapseButton().blur();
      fireEvent.keyDown(document.body, { key: "Tab", shiftKey: true });
      expect(document.activeElement).toBe(fitButton());
    });

    it("moves focus to Collapse when it lands on the renderer's container, and Tab goes on from there", async () => {
      await loadedImage();
      fireEvent.click(expandButton());
      const container = lastRenderer().container;
      container.tabIndex = -1;
      act(() => {
        container.focus();
      });
      expect(document.activeElement).toBe(collapseButton());
      tab();
      expect(document.activeElement).toBe(fitButton());
    });

    it("leaves Tab alone once collapsed", async () => {
      await loadedImage();
      fireEvent.click(expandButton());
      fireEvent.click(collapseButton());
      expect(fireEvent.keyDown(expandButton(), { key: "Tab" })).toBe(true);
      expect(document.activeElement).toBe(expandButton());
    });
  });

  describe("Keys, buttons and the zoom", () => {
    const key = (name: string, init: KeyboardEventInit = {}) =>
      fireEvent.keyDown(document.activeElement ?? document.body, {
        key: name,
        ...init,
      });
    const buttonNames = () =>
      within(viewer())
        .getAllByRole("button")
        .map((button) => button.textContent);

    async function expanded() {
      await loadedImage();
      fireEvent.click(expandButton());
      return lastRenderer();
    }

    it("shows only Collapse and Fit, and the zoom in the mono face, while frames are complete", async () => {
      const renderer = await expanded();
      act(() => {
        renderer.draw(true);
      });
      expect(buttonNames().sort()).toEqual(["Collapse", "Fit"]);
      expect(readout()).toBe("35%");
      expect(viewer().querySelector(".viewer-zoom")?.tagName).toBe("SPAN");
    });

    it("zooms by √2 with + and =, so two presses from 100% show 200%", async () => {
      const renderer = await expanded();
      key("1");
      expect(readout()).toBe("100%");
      key("+");
      expect(renderer.calls.at(-1)).toEqual(["zoomBy", Math.SQRT2]);
      expect(readout()).toBe("141%");
      key("=");
      expect(readout()).toBe("200%");
    });

    it("zooms out by √2 with -, and not below fit", async () => {
      const renderer = await expanded();
      key("1");
      key("-");
      expect(renderer.calls.at(-1)).toEqual(["zoomBy", Math.SQRT1_2]);
      expect(readout()).toBe("71%");
      key("0");
      expect(readout()).toBe("35%");
      key("-");
      expect(readout()).toBe("35%");
    });

    it("stays at 800% on +", async () => {
      const renderer = await expanded();
      act(() => {
        renderer.zoomTo(8);
      });
      key("+");
      expect(readout()).toBe("800%");
    });

    it("fits with 0 and Fit, and shows 100% with 1, around the centre", async () => {
      const renderer = await expanded();
      key("1");
      expect(renderer.calls.at(-1)).toEqual(["zoomTo", 1, undefined]);
      key("0");
      expect(renderer.calls.at(-1)).toEqual(["fit"]);
      expect(readout()).toBe("35%");
      act(() => {
        renderer.zoomTo(3);
      });
      fireEvent.click(within(viewer()).getByRole("button", { name: "Fit" }));
      expect(renderer.calls.at(-1)).toEqual(["fit"]);
      expect(readout()).toBe("35%");
    });

    it.each([
      ["ArrowLeft", -180, 0],
      ["ArrowRight", 180, 0],
      ["ArrowUp", 0, -112.5],
      ["ArrowDown", 0, 112.5],
    ])("pans by an eighth of the window with %s", async (name, x, y) => {
      const renderer = await expanded();
      expect(key(name)).toBe(false);
      expect(renderer.calls.at(-1)).toEqual(["panBy", x, y]);
    });

    it.each(["ctrlKey", "altKey", "metaKey"])(
      "leaves keys with %s held to the browser",
      async (modifier) => {
        const renderer = await expanded();
        expect(key("+", { [modifier]: true })).toBe(true);
        expect(key("0", { [modifier]: true })).toBe(true);
        expect(renderer.calls).toEqual([]);
      },
    );

    it("does nothing with the keys while collapsed", async () => {
      const { image } = await loadedImage();
      const box = image.getBoundingClientRect();
      for (const name of ["+", "=", "-", "0", "1", "ArrowRight"]) {
        expect(key(name)).toBe(true);
      }
      expect(renderers()).toEqual([]);
      expect(image.getBoundingClientRect()).toEqual(box);
      fireEvent.click(expandButton());
      fireEvent.click(
        within(viewer()).getByRole("button", { name: "Collapse" }),
      );
      const renderer = lastRenderer();
      const calls = renderer.calls.length;
      key("+");
      key("1");
      expect(renderer.calls).toHaveLength(calls);
    });

    it("shows 100% at a double-click's point at fit, and fits on a double-click at any other zoom", async () => {
      const renderer = await expanded();
      act(() => {
        renderer.report({ type: "double-click", at: { x: 300, y: 200 } });
      });
      expect(renderer.calls.at(-1)).toEqual(["zoomTo", 1, { x: 300, y: 200 }]);
      expect(readout()).toBe("100%");
      act(() => {
        renderer.zoomTo(2.5);
        renderer.report({ type: "double-click", at: { x: 300, y: 200 } });
      });
      expect(renderer.calls.at(-1)).toEqual(["fit"]);
      expect(readout()).toBe("35%");
    });

    it("writes each drawn frame on the dialog", async () => {
      const renderer = await expanded();
      act(() => {
        renderer.report({
          type: "frame",
          zoom: 2,
          centre: { x: 100, y: 50.5 },
          smoothing: false,
          complete: true,
        });
      });
      expect(viewer().dataset).toMatchObject({
        zoom: "2",
        centre: "100,50.5",
        smoothing: "false",
        complete: "true",
      });
    });

    it("zooms on Safari's pinch over the renderer's container while expanded, and not after", async () => {
      const renderer = await expanded();
      key("1");
      const gesture = (type: string, fields: object = {}) =>
        Object.assign(new Event(type, { cancelable: true }), fields);
      const container = renderer.container;
      act(() => {
        container.dispatchEvent(gesture("gesturestart"));
        container.dispatchEvent(
          gesture("gesturechange", { scale: 1.5, clientX: 720, clientY: 450 }),
        );
      });
      expect(renderer.calls.at(-1)).toEqual([
        "zoomTo",
        1.5,
        { x: 720, y: 450 },
      ]);
      expect(readout()).toBe("150%");
      fireEvent.click(
        within(viewer()).getByRole("button", { name: "Collapse" }),
      );
      const calls = renderer.calls.length;
      container.dispatchEvent(gesture("gesturestart"));
      container.dispatchEvent(gesture("gesturechange", { scale: 2 }));
      expect(renderer.calls).toHaveLength(calls);
    });
  });

  describe("Loading full resolution", () => {
    const error = "This image could not be shown at full resolution.";
    const retryButton = () =>
      within(viewer()).getByRole("button", { name: "Retry" });

    // Expands with fake timers, which the viewer's 5-second timer uses.
    async function expanded({ ready = true } = {}) {
      await loadedImage();
      vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
      fireEvent.click(expandButton());
      const renderer = lastRenderer();
      if (ready) {
        act(() => {
          renderer.draw(true);
          renderer.report({ type: "ready" });
        });
      }
      return renderer;
    }

    it("shows the loading indicator while a frame at 100% is not complete, and hides it on a complete one", async () => {
      const renderer = await expanded();
      renderer.complete = false;
      fireEvent.keyDown(document.body, { key: "1" });
      expect(readout()).toBe("100% · loading…");
      act(() => {
        renderer.draw(true);
      });
      expect(readout()).toBe("100%");
    });

    it("shows no loading indicator below 100%, even before full coverage", async () => {
      const renderer = await expanded();
      act(() => {
        renderer.draw(false);
      });
      expect(readout()).toBe("35%");
    });

    it("shows the error and Retry 5 seconds after 100% stays incomplete, not before, and the keys and Fit keep working", async () => {
      const renderer = await expanded();
      renderer.complete = false;
      fireEvent.keyDown(document.body, { key: "1" });
      act(() => {
        vi.advanceTimersByTime(4999);
      });
      expect(screen.queryByText(error)).toBeNull();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      expect(within(viewer()).getByRole("alert").textContent).toContain(error);
      expect(retryButton()).toBeTruthy();
      expect(renderer.calls).not.toContainEqual(["destroy"]);
      fireEvent.keyDown(document.body, { key: "+" });
      expect(readout()).toBe("141% · loading…");
      fireEvent.click(within(viewer()).getByRole("button", { name: "Fit" }));
      expect(renderer.calls.at(-1)).toEqual(["fit"]);
      expect(readout()).toBe("35%");
    });

    it("shows the error over the placeholder when ready does not come 5 seconds after Expand", async () => {
      await expanded({ ready: false });
      act(() => {
        vi.advanceTimersByTime(4999);
      });
      expect(screen.queryByText(error)).toBeNull();
      act(() => {
        vi.advanceTimersByTime(1);
      });
      screen.getByText(error);
      expect(placeholder()).not.toBeNull();
    });

    it("tries again with Retry: the error goes, the renderer retries, and the timer starts again", async () => {
      const renderer = await expanded();
      renderer.complete = false;
      fireEvent.keyDown(document.body, { key: "1" });
      act(() => {
        vi.advanceTimersByTime(5000);
      });
      fireEvent.click(retryButton());
      expect(renderer.calls.at(-1)).toEqual(["retry"]);
      expect(screen.queryByText(error)).toBeNull();
      act(() => {
        vi.advanceTimersByTime(5000);
      });
      screen.getByText(error);
      fireEvent.click(retryButton());
      act(() => {
        renderer.draw(true);
      });
      expect(screen.queryByText(error)).toBeNull();
      expect(readout()).toBe("100%");
      act(() => {
        vi.advanceTimersByTime(10000);
      });
      expect(screen.queryByText(error)).toBeNull();
    });

    it("shows no error when the zoom drops below 100% before 5 seconds", async () => {
      const renderer = await expanded();
      renderer.complete = false;
      fireEvent.keyDown(document.body, { key: "1" });
      act(() => {
        vi.advanceTimersByTime(3000);
      });
      fireEvent.keyDown(document.body, { key: "0" });
      act(() => {
        vi.advanceTimersByTime(10000);
      });
      expect(screen.queryByText(error)).toBeNull();
    });

    it("keeps Tab on Collapse, Fit and Retry while Retry shows, wrapping", async () => {
      const renderer = await expanded();
      renderer.complete = false;
      fireEvent.keyDown(document.body, { key: "1" });
      act(() => {
        vi.advanceTimersByTime(5000);
      });
      const collapse = within(viewer()).getByRole("button", {
        name: "Collapse",
      });
      const fit = within(viewer()).getByRole("button", { name: "Fit" });
      collapse.focus();
      const order: (Element | null)[] = [];
      for (let press = 0; press < 3; press += 1) {
        fireEvent.keyDown(document.activeElement ?? document.body, {
          key: "Tab",
        });
        order.push(document.activeElement);
      }
      expect(order).toEqual([fit, retryButton(), collapse]);
      fireEvent.keyDown(collapse, { key: "Tab", shiftKey: true });
      expect(document.activeElement).toBe(retryButton());
    });
  });

  describe("The window and the device pixel ratio", () => {
    // A `matchMedia` that records each query and lets the test raise its
    // `change`.
    function stubMatchMedia() {
      const queries: { media: string; listeners: Set<() => void> }[] = [];
      vi.stubGlobal("matchMedia", (media: string) => {
        const query = { media, listeners: new Set<() => void>() };
        queries.push(query);
        return {
          media,
          matches: true,
          addEventListener: (_: string, listener: () => void) =>
            query.listeners.add(listener),
          removeEventListener: (_: string, listener: () => void) =>
            query.listeners.delete(listener),
        };
      });
      return queries;
    }

    async function expandedAt(width: number, height: number, ratio: number) {
      setWindow(width, height, ratio);
      await loadedImage(1600, 1200);
      fireEvent.click(expandButton());
      const renderer = lastRenderer();
      act(() => {
        renderer.draw(true);
        renderer.report({ type: "ready" });
      });
      return renderer;
    }

    it("keeps fit when a window at fit becomes narrower", async () => {
      const renderer = await expandedAt(800, 600, 1.5);
      expect(readout()).toBe("75%");
      setWindow(600, 600, 1.5);
      fireEvent(window, new Event("resize"));
      expect(renderer.calls.at(-1)).toEqual(["resize", "fit"]);
      // 900 device pixels across for 1,600 image pixels.
      expect(readout()).toBe("56%");
    });

    it("keeps 400% when the window becomes narrower", async () => {
      const renderer = await expandedAt(800, 600, 1.5);
      act(() => {
        renderer.zoomTo(4);
      });
      setWindow(600, 600, 1.5);
      fireEvent(window, new Event("resize"));
      expect(renderer.calls.at(-1)).toEqual(["resize", { zoom: 4 }]);
      expect(readout()).toBe("400%");
    });

    it("keeps 100% when the device pixel ratio changes with no resize, and watches the new ratio", async () => {
      const queries = stubMatchMedia();
      const renderer = await expandedAt(800, 600, 1.5);
      expect(queries.map((query) => query.media)).toEqual([
        "(resolution: 1.5dppx)",
      ]);
      act(() => {
        renderer.zoomTo(1);
      });
      vi.stubGlobal("devicePixelRatio", 1);
      act(() => {
        for (const listener of queries[0].listeners) listener();
      });
      expect(renderer.calls.at(-1)).toEqual(["resize", { zoom: 1 }]);
      expect(readout()).toBe("100%");
      expect(queries.map((query) => query.media)).toEqual([
        "(resolution: 1.5dppx)",
        "(resolution: 1dppx)",
      ]);
      expect(queries[0].listeners.size).toBe(0);
      expect(queries[1].listeners.size).toBe(1);
    });

    it("shows the zoom the renderer reports after a resize", async () => {
      const renderer = await expandedAt(800, 600, 1.5);
      setWindow(600, 600, 1.5);
      fireEvent(window, new Event("resize"));
      act(() => {
        renderer.report({
          type: "frame",
          zoom: 0.6,
          centre: { x: 800, y: 600 },
          smoothing: true,
          complete: true,
        });
      });
      expect(readout()).toBe("60%");
    });

    it("stops listening once collapsed", async () => {
      const queries = stubMatchMedia();
      const renderer = await expandedAt(800, 600, 1.5);
      fireEvent.click(
        within(viewer()).getByRole("button", { name: "Collapse" }),
      );
      const calls = renderer.calls.length;
      fireEvent(window, new Event("resize"));
      expect(renderer.calls).toHaveLength(calls);
      expect(queries.every((query) => query.listeners.size === 0)).toBe(true);
    });
  });

  it("keeps the page's one <img>, its src and its single request through expanding and collapsing", async () => {
    const { fetch, image } = await loadedImage();
    const src = image.getAttribute("src");
    const images = document.querySelectorAll("img").length;
    fireEvent.click(expandButton());
    act(() => {
      lastRenderer().zoomTo(4);
    });
    fireEvent.click(within(viewer()).getByRole("button", { name: "Collapse" }));
    expect(screen.getByRole("img", { name: "nebula.png" })).toBe(image);
    expect(image.getAttribute("src")).toBe(src);
    expect(document.querySelectorAll("img")).toHaveLength(images);
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(lastRenderer().calls.at(-1)).toEqual(["destroy"]);
  });

  it("shows the image whole, its name and its facts after collapsing", async () => {
    await loadedImage();
    fireEvent.click(expandButton());
    fireEvent.click(within(viewer()).getByRole("button", { name: "Collapse" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("img", { name: "nebula.png" })).toBeTruthy();
    expect(screen.getByRole("heading", { name: "nebula.png" })).toBeTruthy();
    expect(terms()).toEqual(["Format", "File size", "Processing"]);
    expect(definitions()).toEqual(["PNG", "1,234,567 bytes", "Done"]);
  });
});

// The custom properties tokens.css defines. `pnpm tokens:check` keeps that
// file equal to what DESIGN.md defines.
const tokens = new Set(
  [...tokensCss.matchAll(/(--sr-[\w-]+)\s*:/g)].map((match) => match[1]),
);

// Properties whose values are colors, sizes, spacing or fonts.
const DESIGNED =
  /^(color|background(-color)?|border(-(top|right|bottom|left))?(-(color|width))?|font(-(family|size|weight))?|line-height|gap|row-gap|column-gap|padding(-\w+)?|margin(-\w+)?|width|height|min-(width|height)|max-(width|height)|flex(-basis)?|top|right|bottom|left|inset)$/;

// Each designed declaration whose value holds anything a token should give:
// a length, a color or a font name, or a custom property DESIGN.md does not
// define. Keywords such as `solid`, `auto` and `0`, unitless flex factors,
// and a share of the container such as `100%` are not design values.
function rawValues(css: string): string[] {
  const body = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const found: string[] = [];
  for (const [, property, value] of body.matchAll(
    /([\w-]+)\s*:\s*([^;{}]+);/g,
  )) {
    if (!DESIGNED.test(property)) continue;
    const unknown = [...value.matchAll(/var\(\s*(--[\w-]+)\s*\)/g)]
      .map((match) => match[1])
      .filter((name) => !tokens.has(name));
    const rest = value.replace(/var\(\s*--[\w-]+\s*\)/g, "");
    const raw =
      /\d(px|em|rem|vh|vw|ch)\b|#[0-9a-f]{3,8}\b|(rgb|hsl)a?\(/i.test(rest) ||
      (/^font(-family)?$/.test(property) && /[a-z]/i.test(rest)) ||
      (/^(color|background)/.test(property) &&
        /\b(?!(transparent|inherit|currentcolor)\b)[a-z]+\b/i.test(rest)) ||
      (/^border/.test(property) &&
        /\b(?!(solid|dashed|dotted|none)\b)[a-z]+\b/i.test(rest));
    if (raw || unknown.length > 0) found.push(`${property}: ${value.trim()}`);
  }
  return found;
}

// The declarations of one rule, by its exact selector, as written.
function declarations(css: string, selector: string): Record<string, string> {
  const body = css.replace(/\/\*[\s\S]*?\*\//g, "");
  for (const [, selectors, block] of body.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const names = selectors.split(",").map((name) => name.trim());
    if (!names.includes(selector)) continue;
    return Object.fromEntries(
      [...block.matchAll(/([\w-]+)\s*:\s*([^;]+);/g)].map((match) => [
        match[1],
        match[2].replace(/\s+/g, " ").trim(),
      ]),
    );
  }
  return {};
}

describe("ImageViewer.css", () => {
  it("gives every color, size, spacing and font as a DESIGN.md token", () => {
    expect(imageViewerCss).toMatch(/var\(--sr-/);
    expect(rawValues(imageViewerCss)).toEqual([]);
  });

  it("fills the window with the open dialog, with no margin or border", () => {
    expect(declarations(imageViewerCss, ".image-viewer")).toMatchObject({
      position: "fixed",
      inset: "0",
      width: "100%",
      height: "100%",
      "max-width": "none",
      "max-height": "none",
      margin: "0",
      padding: "0",
      border: "none",
    });
  });

  it("gives the image square corners: only the bars are rounded here", () => {
    const rounded = [
      ...imageViewerCss
        .replace(/\/\*[\s\S]*?\*\//g, "")
        .matchAll(/([^{}]+)\{[^{}]*border-radius\s*:\s*([^;]+);/g),
    ].map((match) => [match[1].trim(), match[2].trim()]);
    expect(rounded).toEqual([[".viewer-bar", "var(--sr-radius-8)"]]);
  });

  it("shows the zoom level in the mono face, and the buttons as compact quiet buttons", () => {
    expect(declarations(imageViewerCss, ".viewer-zoom")).toMatchObject({
      "font-family": "var(--sr-font-family-mono)",
      "font-size": "var(--sr-font-size-11)",
      "font-variant-numeric": "tabular-nums",
    });
    expect(
      declarations(imageViewerCss, ".button-quiet.button-compact"),
    ).toMatchObject({
      padding: "var(--sr-spacing-4) var(--sr-spacing-8)",
      "font-size": "var(--sr-font-size-12)",
    });
  });

  it("lets a drag, the wheel and a pinch through the placeholder to the renderer", () => {
    const body = imageViewerCss.replace(/\/\*[\s\S]*?\*\//g, "");
    expect(body).toMatch(
      /(^|\})\s*\.image-viewer-placeholder\s*\{\s*pointer-events:\s*none;\s*\}/,
    );
  });

  it("floats the controls over the image", () => {
    expect(declarations(imageViewerCss, ".viewer-bar")).toMatchObject({
      position: "absolute",
    });
    expect(declarations(imageViewerCss, ".viewer-top-right")).toEqual({
      top: "var(--sr-spacing-8)",
      right: "var(--sr-spacing-8)",
    });
    expect(declarations(imageViewerCss, ".viewer-bottom-left")).toEqual({
      bottom: "var(--sr-spacing-8)",
      left: "var(--sr-spacing-8)",
    });
  });
});

describe("AssetPage.css", () => {
  it("shows the zoom-in pointer over the loaded image, and Expand at its top-right corner", () => {
    expect(declarations(assetPageCss, ".asset-image-loaded")).toEqual({
      cursor: "zoom-in",
    });
    expect(declarations(assetPageCss, ".asset-expand")).toEqual({
      top: "var(--sr-spacing-8)",
      right: "var(--sr-spacing-8)",
    });
  });

  it("gives every color, size, spacing and font as a DESIGN.md token", () => {
    expect(assetPageCss).toMatch(/var\(--sr-/);
    expect(rawValues(assetPageCss)).toEqual([]);
  });

  it("finds a raw value or an undefined token", () => {
    // Built at run time, so the check that every used token exists does not
    // find this made-up one in the source.
    const prefix = "--sr-";
    const missing = `var(${prefix}spacing-999)`;
    expect(
      rawValues(
        `.a { padding: 12px; color: #fff; gap: ${missing}; margin: 0; border: var(--sr-border-width-1) solid red; font-family: Inter; flex: 1 0 var(--sr-size-300); }`,
      ),
    ).toEqual([
      "padding: 12px",
      "color: #fff",
      `gap: ${missing}`,
      "border: var(--sr-border-width-1) solid red",
      "font-family: Inter",
    ]);
  });
});

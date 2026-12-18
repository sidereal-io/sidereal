import { existsSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { test, expect, type Page } from "@playwright/test";
import { clampCentre, fitZoom } from "../src/viewerGeometry.ts";
import {
  bringIntoView,
  busy,
  checkScreenshot,
  huge,
  imagePointAt,
  imageSpan,
  installChecks,
  interiorRegion,
  png,
  regionAround,
  settled,
  stripes,
  windowPointOf,
  type LoggedFrame,
  type Mode,
  type OpeningFrame,
  type Rect,
  type View,
} from "./imageViewer.ts";

// The first-image journey, on the stack that `mise run e2e` makes for this
// run: Nova claims the instance, signs in, uploads a real PNG and JPEG in
// one pick, sees each one's processing state under its name, uploads the
// PNG's bytes again under another name and is told it is already there, and
// still sees exactly the two images, each `Done`, after the runner restarts
// the server. Then Nova opens the PNG's asset page and reads its format,
// file size, height, width and processing state, before and after a reload.
// Last, Nova uploads a TIFF, which the browser cannot show itself, reloads
// the Library until its processing is `Done`, and sees it through its
// preview in the Library and on its page. The Rust process test
// (server/crates/server/tests/journey.rs) checks ids and bytes; this test
// checks what Nova sees.
const runDir = process.env.SIDEREAL_E2E_RUN_DIR ?? "";
const runnerPid = Number(process.env.SIDEREAL_E2E_RUNNER_PID);
const fixtures = fileURLToPath(
  new URL("../../server/crates/server/tests/fixtures/", import.meta.url),
);
const images = ["nebula.png", "nebula.jpg"];

// Serial with no retries: a second attempt would find the instance claimed.
test.describe.configure({ mode: "serial", retries: 0 });

async function signIn(page: Page, button: "Claim" | "Sign in") {
  await page.getByLabel("Username").fill("nova");
  await page.getByLabel("Password").fill("correct-horse-battery");
  await page.getByRole("button", { name: button }).click();
}

// An 8-bit RGB TIFF of `width` by `height`: little-endian, one uncompressed
// strip, built here so the journey needs no committed file.
function rgbTiff(width: number, height: number): Buffer {
  const pixels = Buffer.alloc(width * height * 3);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      pixels.set([(x * 2) % 256, (y * 3) % 256, 120], (y * width + x) * 3);
    }
  }
  // Header, then the pixels, then the three bits-per-sample values, then
  // the directory.
  const bitsAt = 8 + pixels.length;
  const directoryAt = bitsAt + 6;
  const entries: [tag: number, type: number, value: number, count?: number][] =
    [
      [256, 4, width],
      [257, 4, height],
      [258, 3, bitsAt, 3],
      [259, 3, 1],
      [262, 3, 2],
      [273, 4, 8],
      [277, 3, 3],
      [278, 4, height],
      [279, 4, pixels.length],
      [284, 3, 1],
    ];
  const directory = Buffer.alloc(2 + entries.length * 12 + 4);
  directory.writeUInt16LE(entries.length, 0);
  entries.forEach(([tag, type, value, count = 1], index) => {
    const at = 2 + index * 12;
    directory.writeUInt16LE(tag, at);
    directory.writeUInt16LE(type, at + 2);
    directory.writeUInt32LE(count, at + 4);
    if (type === 3 && count === 1) directory.writeUInt16LE(value, at + 8);
    else directory.writeUInt32LE(value, at + 8);
  });
  const header = Buffer.from([0x49, 0x49, 0x2a, 0, 0, 0, 0, 0]);
  header.writeUInt32LE(directoryAt, 4);
  const bits = Buffer.alloc(6);
  [8, 8, 8].forEach((value, index) => bits.writeUInt16LE(value, index * 2));
  return Buffer.concat([header, pixels, bits, directory]);
}

// The processing state under an image's name in the Library.
const stateOf = (page: Page, name: string) =>
  page.getByRole("link", { name }).locator(".library-state");

// The upload answers before the worker carries out the image's goal, and
// the Library shows the state as of its last load. The worker may already
// have finished a small image when the list loads.
async function expectJustUploaded(page: Page, name: string) {
  await expect(stateOf(page, name)).toHaveText(/^(Pending|Running|Done)$/);
}

// Reloads the Library until it shows `Done` under the image's name.
async function reloadUntilDone(page: Page, name: string, timeout = 60_000) {
  await expect(async () => {
    await page.reload();
    await expect(stateOf(page, name)).toHaveText("Done", { timeout: 2_000 });
  }).toPass({ timeout, intervals: [250, 500, 1_000] });
}

// The image is on screen and the browser decoded it.
async function expectShown(page: Page, name: string) {
  await expect(page.getByText(name, { exact: true })).toBeVisible();
  const image = page.getByRole("img", { name });
  await expect(image).toBeVisible();
  await expect
    .poll(() =>
      image.evaluate(
        (element: HTMLImageElement) =>
          element.complete && element.naturalWidth > 0,
      ),
    )
    .toBe(true);
}

test("Nova uploads a PNG and a JPEG and sees them after a restart", async ({
  page,
}) => {
  expect(runDir, "run this suite with `mise run e2e`").not.toBe("");
  expect(Number.isInteger(runnerPid) && runnerPid > 0).toBe(true);
  // The restart may wait up to 300 seconds for the new server.
  test.setTimeout(420_000);

  await page.goto("/");
  await signIn(page, "Claim");
  await signIn(page, "Sign in");
  await expect(
    page.getByText("No images yet. Upload an image to start."),
  ).toBeVisible();

  // Both images in one pick, through the browser's multiple-file picker.
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Upload" }).click();
  await (await chooser).setFiles(images.map((name) => join(fixtures, name)));
  for (const name of images) {
    await expect(page.getByText(`${name} was uploaded.`)).toBeVisible();
    await expectShown(page, name);
    await expectJustUploaded(page, name);
  }

  // The same bytes as nebula.png, under another name, find that image.
  const again = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Upload" }).click();
  const picker = await again;
  await picker.setFiles({
    name: "m31-final.png",
    mimeType: "image/png",
    buffer: readFileSync(join(fixtures, "nebula.png")),
  });
  await expect(
    page.getByText("m31-final.png is already in the library as nebula.png."),
  ).toBeVisible();
  await expect(page.getByRole("img")).toHaveCount(images.length);

  // Ask the runner to restart the server, and wait until the new one is up.
  process.kill(runnerPid, "SIGUSR1");
  await expect
    .poll(() => existsSync(join(runDir, "ready-1")), {
      timeout: 330_000,
      intervals: [200],
    })
    .toBe(true);

  await page.reload();
  for (const name of images) await expectShown(page, name);
  await expect(page.getByRole("img")).toHaveCount(images.length);
  // Each goal ends after the restart, if it had not before.
  for (const name of images) await reloadUntilDone(page, name);
});

test("Nova opens an image's page, reads its facts, reloads it and goes back", async ({
  page,
}) => {
  const name = "nebula.png";
  const bytes = new Intl.NumberFormat("en-US").format(
    statSync(join(fixtures, name)).size,
  );
  // nebula.png is 32 by 24 pixels.
  const terms = ["Format", "File size", "Height", "Width", "Processing"];
  const values = ["PNG", `${bytes} bytes`, "24 pixels", "32 pixels", "Done"];
  const expectFacts = async () => {
    await expect(page.getByRole("term")).toHaveText(terms);
    await expect(page.getByRole("definition")).toHaveText(values);
  };

  await page.goto("/");
  await signIn(page, "Sign in");
  await expectShown(page, name);

  await page.getByRole("link", { name }).click();
  await expect(page).toHaveURL(/\/assets\/[0-9a-f-]{36}$/);
  await expect(page.getByRole("heading", { name })).toBeVisible();
  await expectShown(page, name);
  await expectFacts();

  const address = page.url();
  await page.reload();
  await expect(page).toHaveURL(address);
  await expect(page.getByRole("heading", { name })).toBeVisible();
  await expectFacts();

  // On a phone-width window the column fits inside the window.
  await page.setViewportSize({ width: 320, height: 640 });
  await expect
    .poll(async () => {
      const box = await page.getByRole("heading", { name }).boundingBox();
      return box === null ? Infinity : box.x + box.width;
    })
    .toBeLessThanOrEqual(320);

  await page.goBack();
  await expect(page).toHaveURL(/\/$/);
  await expect(page.getByRole("region", { name: "Library" })).toBeVisible();
  for (const image of images) await expectShown(page, image);
});

test("Nova uploads a TIFF and sees it through its preview", async ({
  page,
}) => {
  const name = "m42.tif";
  const tiff = rgbTiff(120, 80);
  const bytes = new Intl.NumberFormat("en-US").format(tiff.length);
  const terms = ["Format", "File size", "Height", "Width", "Processing"];
  const values = ["TIFF", `${bytes} bytes`, "80 pixels", "120 pixels", "Done"];
  const preview = /^\/api\/assets\/[0-9a-f-]{36}\/preview$/;
  const expectPage = async () => {
    await expect(page.getByRole("heading", { name })).toBeVisible();
    await expectShown(page, name);
    await expect(page.getByRole("img", { name })).toHaveAttribute(
      "src",
      preview,
    );
    await expect(page.getByRole("term")).toHaveText(terms);
    await expect(page.getByRole("definition")).toHaveText(values);
  };

  await page.goto("/");
  await signIn(page, "Sign in");
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Upload" }).click();
  await (
    await chooser
  ).setFiles({ name, mimeType: "image/tiff", buffer: tiff });
  await expect(page.getByText(`${name} was uploaded.`)).toBeVisible();
  await expectJustUploaded(page, name);
  await reloadUntilDone(page, name);
  await expectShown(page, name);
  await expect(page.getByRole("img", { name })).toHaveAttribute("src", preview);

  await page.getByRole("link", { name }).click();
  await expect(page).toHaveURL(/\/assets\/[0-9a-f-]{36}$/);
  await expectPage();
  await page.reload();
  await expectPage();
});

// The image viewer (tasks 4.1 to 4.3). The large image is bigger than the
// window on both axes and than one 1,024-pixel tile.
const large = { name: "viewer-large.png", width: 1600, height: 1200 };

async function upload(page: Page, name: string, buffer: Buffer) {
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Upload" }).click();
  await (await chooser).setFiles({ name, mimeType: "image/png", buffer });
  // Large viewer fixtures can still be uploading after five seconds.
  await expect(page.getByText(`${name} was uploaded.`)).toBeVisible({
    timeout: 30_000,
  });
  // The viewer tests open the image once its preview is made.
  await reloadUntilDone(page, name, 180_000);
}

// Signs in, uploads the image if the Library does not show it yet, and
// opens its asset page once its image has loaded.
async function openImage(
  page: Page,
  name: string,
  make: () => Buffer,
  signedIn = false,
) {
  if (!signedIn) {
    await page.goto("/");
    await signIn(page, "Sign in");
  }
  await expect(page.getByRole("region", { name: "Library" })).toBeVisible();
  // The earlier tests' images show once the Library has loaded.
  await expect(page.getByRole("link", { name: "nebula.png" })).toBeVisible();
  if ((await page.getByRole("link", { name }).count()) === 0) {
    await upload(page, name, make());
  }
  await expectShown(page, name);
  await page.getByRole("link", { name }).click();
  await expect(page).toHaveURL(/\/assets\/[0-9a-f-]{36}$/);
  await expectShown(page, name);
}

const viewerDialog = (page: Page) => page.locator("dialog.image-viewer[open]");
const readout = (page: Page) => viewerDialog(page).locator(".viewer-zoom");

async function expand(page: Page) {
  await page.getByRole("button", { name: "Expand" }).click();
  await expect(viewerDialog(page)).toBeVisible();
  // The renderer has drawn: the placeholder is gone.
  await expect(
    viewerDialog(page).locator(".image-viewer-placeholder"),
  ).toHaveCount(0);
}

async function focusedName(page: Page) {
  return page.evaluate(() => document.activeElement?.textContent ?? "");
}

// Checks one opening: every frame from the open until the placeholder goes,
// and the first frame after, shows the image at every inside point, and
// each frame of the final window shows the background at every outside
// point.
function expectOpening(frames: OpeningFrame[]) {
  const first = frames.findIndex((frame) => frame.open);
  expect(first, "the dialog opened").toBeGreaterThanOrEqual(0);
  const ready = frames.findIndex(
    (frame, index) => index > first && frame.open && !frame.placeholder,
  );
  expect(ready, "the placeholder went").toBeGreaterThan(first);
  for (const [index, frame] of frames.slice(first, ready + 1).entries()) {
    expect(frame.open, `frame ${String(index)} open`).toBe(true);
    expect(frame.insideBad, `frame ${String(index)} shows the image`).toBe("");
    if (frame.placeholder) {
      expect(frame.size.every((side) => side > 0)).toBe(true);
    }
  }
  for (const [index, frame] of frames.slice(first).entries()) {
    expect(
      frame.outsideBad,
      `the background beyond the fit, frame ${String(index)} of ${String(frames.length - first)}, ready at ${String(ready - first)}: ${JSON.stringify(frames.slice(first, first + index + 2).map((f) => [f.width, f.placeholder, f.size]))}`,
    ).toBe("");
  }
}

test.describe("The image viewer, in a window of 800 by 600 at a ratio of 1.5", () => {
  test.use({ viewport: { width: 800, height: 600 }, deviceScaleFactor: 1.5 });
  test.beforeEach(async ({ page }) => {
    await installChecks(page);
  });

  test("Nova expands the large image with one fetch, no blank frame and the keyboard", async ({
    page,
  }) => {
    test.setTimeout(240_000);
    await openImage(page, large.name, () =>
      png(large.width, large.height, busy),
    );
    const src = await page
      .getByRole("img", { name: large.name })
      .getAttribute("src");
    const address = new URL(src ?? "", page.url()).href;

    // From here on, every request for the image fails, and is logged.
    const requests: string[] = [];
    page.on("request", (request) => {
      if (request.url() === address) requests.push(request.url());
    });
    await page.route(address, (route) => route.abort());

    const cdp = await page.context().newCDPSession(page);
    await cdp.send("Emulation.setCPUThrottlingRate", { rate: 6 });

    // At fit, the image fills the 1,200 by 900 device-pixel window: its
    // centre shows the image on every frame.
    await page.evaluate(() => {
      window.imageViewerChecks.watchOpening({
        inside: [[600, 450]],
        outside: [],
        outsideFrom: 0,
      });
    });
    await expand(page);
    await page.waitForTimeout(100);
    expectOpening(
      await page.evaluate(() => window.imageViewerChecks.stopOpening()),
    );
    await viewerDialog(page).getByRole("button", { name: "Collapse" }).click();
    await expect(viewerDialog(page)).toHaveCount(0);

    // Again, narrowing the window to 600 by 600 as the viewer opens. At the
    // new fit, 900 ÷ 1,600, the image is 900 by 675 device pixels, from
    // 112.5 to 787.5 down: a grid of 16 by 16 points on it, corners
    // included, and 8 points 2 device pixels above and below it. Its sides
    // are the window's sides, so there is nothing to read beyond them.
    const inside: [number, number][] = [];
    for (let i = 0; i < 16; i += 1) {
      for (let j = 0; j < 16; j += 1) {
        inside.push([
          Math.round((i * 899) / 15),
          Math.round(113 + (j * (786 - 113)) / 15),
        ]);
      }
    }
    const outside: [number, number][] = [];
    for (let i = 0; i < 8; i += 1) {
      const x = Math.round(20 + (i * 860) / 7);
      outside.push([x, 110], [x, 789]);
    }
    await page.evaluate(
      ([inner, outer]) => {
        window.imageViewerChecks.watchOpening({
          inside: inner,
          outside: outer,
          outsideFrom: 600,
        });
      },
      [inside, outside] as const,
    );
    // The press, then at once the new window size, so it lands while the
    // placeholder shows.
    const expandButton = await page
      .getByRole("button", { name: "Expand" })
      .elementHandle();
    await Promise.all([
      expandButton.evaluate((button: HTMLButtonElement) => {
        button.click();
      }),
      page.setViewportSize({ width: 600, height: 600 }),
    ]);
    await expect(viewerDialog(page)).toBeVisible();
    await expect(
      viewerDialog(page).locator(".image-viewer-placeholder"),
    ).toHaveCount(0);
    await page.waitForTimeout(100);
    const resized = await page.evaluate(() =>
      window.imageViewerChecks.stopOpening(),
    );
    expect(
      resized.some((frame) => frame.placeholder && frame.width === 600),
      "the window narrowed while the placeholder showed",
    ).toBe(true);
    expectOpening(resized);

    // Zoom to 400% and collapse: still no request for the image.
    for (const key of ["1", "+", "+", "+", "+"]) await page.keyboard.press(key);
    await expect(readout(page)).toHaveText(/^400%/);
    await page.keyboard.press("Escape");
    await expect(viewerDialog(page)).toHaveCount(0);
    expect(requests).toEqual([]);

    await cdp.send("Emulation.setCPUThrottlingRate", { rate: 1 });
    await page.setViewportSize({ width: 800, height: 600 });

    // The viewer covers the top bar, and Tab stays on its buttons.
    const bar = await page.locator("header.app-bar").boundingBox();
    if (!bar) throw new Error("no top bar");
    await expand(page);
    expect(
      await page.evaluate(
        ([x, y]) =>
          document.elementFromPoint(x, y)?.closest("dialog.image-viewer") !==
          null,
        [bar.x + bar.width / 2, bar.y + bar.height / 2] as const,
      ),
    ).toBe(true);
    const buttons = ["Collapse", "Fit"];
    for (const key of [
      "Tab",
      "Tab",
      "Tab",
      "Shift+Tab",
      "Shift+Tab",
      "Shift+Tab",
    ]) {
      await page.keyboard.press(key);
      expect(buttons).toContain(await focusedName(page));
    }
    await page.mouse.click(400, 300);
    expect(buttons).toContain(await focusedName(page));
    await page.keyboard.press("Shift+Tab");
    expect(buttons).toContain(await focusedName(page));
    await page.mouse.click(300, 200);
    expect(buttons).toContain(await focusedName(page));
    await page.keyboard.press("Tab");
    expect(buttons).toContain(await focusedName(page));
    await page.keyboard.press("Escape");
    await expect(viewerDialog(page)).toHaveCount(0);

    // By keyboard only, from the collapsed page.
    await page.evaluate(() => {
      (document.activeElement as HTMLElement | null)?.blur();
    });
    for (let press = 0; press < 30; press += 1) {
      if ((await focusedName(page)) === "Expand") break;
      await page.keyboard.press("Tab");
    }
    expect(await focusedName(page)).toBe("Expand");
    await page.keyboard.press("Enter");
    await expect(viewerDialog(page)).toBeVisible();
    // The renderer acts on keys once it has opened the image.
    await expect(
      viewerDialog(page).locator(".image-viewer-placeholder"),
    ).toHaveCount(0);
    await page.keyboard.press("+");
    const zoomed = await settled(page);
    // 1,600 and 1,200 image pixels at 106%, over a ratio of 1.5, are larger
    // than 800 by 600 CSS pixels.
    expect(zoomed.zoom).toBeGreaterThan(1);
    await page.keyboard.press("ArrowRight");
    const panned = await settled(page);
    expect(panned.centre.x).toBeGreaterThan(zoomed.centre.x);
    await page.keyboard.press("Escape");
    await expect(viewerDialog(page)).toHaveCount(0);
    expect(await focusedName(page)).toBe("Expand");
    expect(requests).toEqual([]);
    await page.unroute(address);

    // Back while expanded leaves the asset page.
    await expand(page);
    await page.goBack();
    await expect(page).toHaveURL(/\/$/);
    await expect(page.getByRole("region", { name: "Library" })).toBeVisible();

    // A reload while expanded shows the asset page collapsed.
    await openImage(page, large.name, () => Buffer.alloc(0), true);
    await expand(page);
    await page.keyboard.press("1");
    const address2 = page.url();
    await page.reload();
    await expect(page).toHaveURL(address2);
    await expect(page.getByRole("heading", { name: large.name })).toBeVisible();
    await expect(page.locator("dialog.image-viewer[open]")).toHaveCount(0);
    await expect(page.getByRole("button", { name: "Expand" })).toBeVisible();
  });
});

const wide = { name: "viewer-wide.png", width: 3200, height: 200 };

// The image's left edge, in CSS pixels from the window's left edge.
function leftEdge(view: View) {
  return view.width / 2 - view.centre.x * (view.zoom / view.ratio);
}

async function press(page: Page, ...keys: string[]) {
  for (const key of keys) await page.keyboard.press(key);
  return settled(page);
}

// A mouse drag over the image by `dx`, `dy` CSS pixels, from the window's
// centre.
async function drag(page: Page, dx: number, dy: number) {
  await page.mouse.move(400, 300);
  await page.mouse.down();
  await page.mouse.move(400 + dx, 300 + dy, { steps: 10 });
  await page.mouse.up();
  return settled(page);
}

test.describe("The image viewer, in a window of 800 by 600 at a ratio of 1", () => {
  test.use({ viewport: { width: 800, height: 600 }, deviceScaleFactor: 1 });
  test.beforeEach(async ({ page }) => {
    await installChecks(page);
  });

  test("Nova pans, turns the wheel, pinches and double-clicks within the limits", async ({
    page,
    browser,
  }) => {
    test.setTimeout(240_000);
    await openImage(page, large.name, () =>
      png(large.width, large.height, busy),
    );
    await expand(page);

    // A drag moves the image by the drag, to within one device pixel.
    let view = await press(page, "1", "+", "+");
    expect(view.zoom).toBeCloseTo(2, 9);
    let moved = await drag(page, -100, 0);
    expect(
      Math.abs(leftEdge(moved) - leftEdge(view) + 100),
    ).toBeLessThanOrEqual(1);

    // Panning stops at the left edge, by the keys and by a drag.
    view = await press(page, ...Array<string>(20).fill("ArrowLeft"));
    expect(Math.abs(leftEdge(view))).toBeLessThanOrEqual(1);
    moved = await drag(page, 100, 0);
    expect(Math.abs(leftEdge(moved))).toBeLessThanOrEqual(1);
    moved = await press(page, "ArrowLeft");
    expect(Math.abs(leftEdge(moved))).toBeLessThanOrEqual(1);
    // From 50 CSS pixels beyond the edge, a drag of 200 stops at the edge.
    moved = await drag(page, -50, 0);
    expect(Math.abs(leftEdge(moved) + 50)).toBeLessThanOrEqual(1);
    moved = await drag(page, 200, 0);
    expect(Math.abs(leftEdge(moved))).toBeLessThanOrEqual(1);

    // A drag that the browser cancels stops panning.
    await page.mouse.move(400, 300);
    await page.mouse.down();
    await page.mouse.move(370, 300, { steps: 3 });
    const before = await settled(page);
    await page.evaluate(() => {
      document
        .querySelector("dialog.image-viewer[open] .image-viewer-stage canvas")
        ?.dispatchEvent(
          new PointerEvent("pointercancel", {
            pointerId: 1,
            pointerType: "mouse",
            isPrimary: true,
            bubbles: true,
          }),
        );
    });
    await page.mouse.move(250, 300, { steps: 5 });
    const after = await settled(page);
    await page.mouse.up();
    expect(after.centre).toEqual(before.centre);

    // The wheel zooms in around the pointer.
    view = await press(page, "0", "1", "+", "+");
    const star = imagePointAt(view, 600, 400);
    await page.mouse.move(600, 400);
    await page.mouse.wheel(0, -100);
    moved = await settled(page);
    expect(moved.zoom).toBeGreaterThan(view.zoom);
    const there = windowPointOf(moved, star.x, star.y);
    expect(Math.abs(there.x - 600)).toBeLessThanOrEqual(1);
    expect(Math.abs(there.y - 400)).toBeLessThanOrEqual(1);

    // At 400% with the left edge at the window's edge, one detent out with
    // the pointer at x = 600 keeps the edge there on every frame.
    await press(page, "0", "1", "+", "+", "+", "+");
    view = await press(page, ...Array<string>(40).fill("ArrowLeft"));
    expect(view.zoom).toBeCloseTo(4, 9);
    expect(Math.abs(leftEdge(view))).toBeLessThanOrEqual(1);
    await page.evaluate(() => {
      window.imageViewerChecks.startLog([
        { rect: { x: 0, y: 0, width: 1, height: 600 }, mode: "covered" },
      ]);
    });
    await page.mouse.move(600, 300);
    await page.mouse.wheel(0, 100);
    const out = await settled(page);
    const frames: LoggedFrame[] = await page.evaluate(() =>
      window.imageViewerChecks.stopLog(),
    );
    expect(frames.length).toBeGreaterThan(0);
    for (const frame of frames) {
      expect(Math.abs(leftEdge(frame))).toBeLessThanOrEqual(1);
      expect(frame.checks[0].reason).toBe("");
    }
    expect(out.zoom).toBeLessThan(4);
    expect(out.zoom).toBeGreaterThanOrEqual(0.5);
    // The same detent with the pointer at the window's centre.
    await press(page, "0", "1", "+", "+", "+", "+");
    await page.mouse.move(400, 300);
    await page.mouse.wheel(0, 100);
    const reference = await settled(page);
    expect(Math.abs(out.zoom - reference.zoom) * 100).toBeLessThanOrEqual(0.5);

    // At 800% the wheel zooms in no further.
    await press(page, "1", "+", "+", "+", "+", "+", "+");
    await expect(readout(page)).toHaveText("800%");
    await page.mouse.wheel(0, -100);
    view = await settled(page);
    expect(view.zoom).toBeCloseTo(8, 9);
    await expect(readout(page)).toHaveText("800%");

    // A double-click at fit shows 100% with the clicked point under the
    // pointer.
    view = await press(page, "0");
    const clicked = imagePointAt(view, 500, 350);
    await page.mouse.dblclick(500, 350);
    await expect(readout(page)).toHaveText("100%");
    moved = await settled(page);
    const under = windowPointOf(moved, clicked.x, clicked.y);
    expect(
      Math.abs(under.x - 500),
      JSON.stringify({ view, clicked, moved, under }),
    ).toBeLessThanOrEqual(1);
    expect(Math.abs(under.y - 350)).toBeLessThanOrEqual(1);
    await page.keyboard.press("Escape");

    // A two-finger pinch on a touch screen zooms around the point between
    // the fingers.
    const touch = await browser.newContext({
      viewport: { width: 800, height: 600 },
      deviceScaleFactor: 1,
      hasTouch: true,
    });
    try {
      const phone = await touch.newPage();
      await installChecks(phone);
      await openImage(phone, large.name, () => Buffer.alloc(0));
      await expand(phone);
      view = await press(phone, "1");
      const between = imagePointAt(view, 400, 300);
      const cdp = await touch.newCDPSession(phone);
      const fingers = (spread: number) => [
        { x: 400 - spread, y: 300, id: 0 },
        { x: 400 + spread, y: 300, id: 1 },
      ];
      await cdp.send("Input.dispatchTouchEvent", {
        type: "touchStart",
        touchPoints: fingers(50),
      });
      for (let step = 1; step <= 10; step += 1) {
        await cdp.send("Input.dispatchTouchEvent", {
          type: "touchMove",
          touchPoints: fingers(50 + step * 10),
        });
      }
      await cdp.send("Input.dispatchTouchEvent", {
        type: "touchEnd",
        touchPoints: [],
      });
      const pinched = await settled(phone);
      expect(pinched.zoom).toBeGreaterThan(1);
      expect(pinched.zoom).toBeLessThanOrEqual(8);
      const point = windowPointOf(pinched, between.x, between.y);
      expect(Math.abs(point.x - 400)).toBeLessThanOrEqual(1);
      expect(Math.abs(point.y - 300)).toBeLessThanOrEqual(1);
    } finally {
      await touch.close();
    }

    // A wide image whose height fits stays centred vertically.
    await page.goto("/");
    await openImage(
      page,
      wide.name,
      () => png(wide.width, wide.height, busy),
      true,
    );
    await expand(page);
    view = await press(page, "1", "+", "+");
    expect(view.zoom).toBeCloseTo(2, 9);
    expect(view.centre.y).toBe(wide.height / 2);
    moved = await drag(page, 0, -100);
    expect(moved.centre.y).toBe(wide.height / 2);
  });
});

const hugeImage = { name: "viewer-huge.png", width: 4800, height: 3600 };
const small = { name: "viewer-small.png", width: 800, height: 600 };

// Shows a zoom from fit with `keys`, brings the tile corner at image pixel
// (1,024, 1,024) into view, and checks a region straddling it and a region
// away from every tile edge in a device-scale screenshot. Returns each
// region's runs of one colour along its rows.
async function checkPixels(
  page: Page,
  keys: string[],
  mode: Mode,
  label: string,
) {
  for (const key of ["0", ...keys]) await page.keyboard.press(key);
  const view = await bringIntoView(page, 1024, 1024);
  const corner = regionAround(view, 1024, 1024);
  const span = imageSpan(view, corner);
  expect(span.left < 1024 && span.right > 1024, `${label}: across x`).toBe(
    true,
  );
  expect(span.top < 1024 && span.bottom > 1024, `${label}: across y`).toBe(
    true,
  );
  const runs: number[][] = [];
  for (const rect of [corner, interiorRegion(view)]) {
    const result = await checkScreenshot(page, rect, mode);
    expect(result.reason, `${label} at ${JSON.stringify(rect)}`).toBe("");
    runs.push(result.runs);
  }
  return { view, runs: runs.flat() };
}

// The 100% and 400% checks.
async function checkSharpZooms(page: Page, label: string) {
  const one = await checkPixels(page, ["1"], "sharp", `${label}, 100%`);
  expect(one.view.zoom).toBeCloseTo(1, 9);
  expect(new Set(one.runs)).toEqual(new Set([1]));
  const four = await checkPixels(
    page,
    ["1", "+", "+", "+", "+"],
    "sharp",
    `${label}, 400%`,
  );
  expect(four.view.zoom).toBeCloseTo(4, 9);
  expect(new Set(four.runs)).toEqual(new Set([4]));
}

// The view a resize to a window should keep, by viewerGeometry's rules.
function keptView(saved: View, width: number, height: number): View {
  const window = { width, height };
  const image = { width: large.width, height: large.height };
  const fit = fitZoom(window, image, saved.ratio);
  const zoom = Math.max(saved.zoom, fit);
  return {
    ...saved,
    width,
    height,
    zoom,
    centre: clampCentre(saved.centre, zoom, window, image, saved.ratio),
  };
}

// The frames a frame log holds for a window width.
function framesAt(frames: LoggedFrame[], width: number) {
  return frames.filter((frame) => frame.width === width);
}

test.describe("The image viewer's pixels, in a window of 800 by 600 at a ratio of 1.5", () => {
  test.use({ viewport: { width: 800, height: 600 }, deviceScaleFactor: 1.5 });
  test.beforeEach(async ({ page }) => {
    await installChecks(page);
  });

  test("Nova sees each image pixel as the browser decoded it, at each zoom and window size", async ({
    page,
    browser,
  }) => {
    test.setTimeout(300_000);
    await openImage(page, large.name, () =>
      png(large.width, large.height, busy),
    );
    await expand(page);

    await checkSharpZooms(page, "800 by 600");
    const between = await checkPixels(page, ["1", "+"], "sharp", "141%");
    await expect(readout(page)).toHaveText("141%");
    expect(between.runs.every((run) => run === 1 || run === 2)).toBe(true);
    expect(between.runs).toContain(2);
    await checkPixels(page, [], "smoothed", "fit");

    // An odd window size at the same ratio.
    await page.setViewportSize({ width: 801, height: 601 });
    await checkSharpZooms(page, "801 by 601");
    await page.setViewportSize({ width: 800, height: 600 });

    // A ratio of 0.75.
    const low = await browser.newContext({
      viewport: { width: 800, height: 600 },
      deviceScaleFactor: 0.75,
    });
    try {
      const lowPage = await low.newPage();
      await installChecks(lowPage);
      await openImage(lowPage, large.name, () => Buffer.alloc(0));
      await expand(lowPage);
      const one = await checkPixels(
        lowPage,
        ["1"],
        "sharp",
        "ratio 0.75, 100%",
      );
      expect(one.view.ratio).toBe(0.75);
    } finally {
      await low.close();
    }

    // At 400%, narrowing the window keeps 400% and the image point at the
    // centre, from the first frame drawn after the resize.
    for (const key of ["0", "1", "+", "+", "+", "+"]) {
      await page.keyboard.press(key);
    }
    const saved = await bringIntoView(page, 1024, 1024);
    const kept = keptView(saved, 600, 600);
    const probe = interiorRegion(kept);
    await page.evaluate((rect: Rect) => {
      window.imageViewerChecks.startLog([{ rect, mode: "sharp" }]);
    }, probe);
    await page.setViewportSize({ width: 600, height: 600 });
    await settled(page);
    const narrowed = framesAt(
      await page.evaluate(() => window.imageViewerChecks.stopLog()),
      600,
    );
    expect(narrowed.length).toBeGreaterThan(0);
    for (const frame of [narrowed[0], narrowed[narrowed.length - 1]]) {
      expect(frame.zoom).toBeCloseTo(4, 9);
      expect(
        Math.abs(frame.centre.x - kept.centre.x) * frame.zoom,
      ).toBeLessThanOrEqual(1);
      expect(
        Math.abs(frame.centre.y - kept.centre.y) * frame.zoom,
      ).toBeLessThanOrEqual(1);
    }
    expect(narrowed[0].checks[0].reason).toBe("");

    // At fit, narrowing the window shows the whole image at the new fit,
    // centred: 900 by 675 device pixels, from 112.5 to 787.5 down.
    await page.setViewportSize({ width: 800, height: 600 });
    await page.keyboard.press("0");
    await settled(page);
    await page.setViewportSize({ width: 600, height: 600 });
    const fitted = await settled(page);
    expect(fitted.zoom).toBeCloseTo(900 / 1600, 9);
    expect(fitted.centre).toEqual({ x: 800, y: 600 });
    const rows: [number, Mode][] = [
      [108, "background"],
      [115, "covered"],
      [784, "covered"],
      [790, "background"],
    ];
    for (const [y, mode] of rows) {
      const result = await checkScreenshot(
        page,
        { x: 100, y, width: 700, height: 2 },
        mode,
      );
      expect(result.reason, `row ${String(y)}`).toBe("");
    }
    await page.setViewportSize({ width: 800, height: 600 });

    // A wheel zoom from fit across 100%: sharp on every frame at 100% or
    // above, smoothed below. A region within 5% of 100% cannot show
    // smoothing, so there only full coverage is checked.
    await page.keyboard.press("0");
    const start = await settled(page);
    const centre = regionAround(start, 800, 600);
    await page.evaluate((rect: Rect) => {
      window.imageViewerChecks.startLog([
        { rect, mode: "sharp" },
        { rect, mode: "smoothed" },
      ]);
    }, centre);
    await page.mouse.move(400, 300);
    for (let detent = 0; detent < 6; detent += 1) {
      await page.mouse.wheel(0, -100);
      await page.waitForTimeout(150);
      const now = await page.evaluate(() => window.imageViewerChecks.view());
      if (now && now.zoom > 1) break;
    }
    const crossed = await settled(page);
    const wheel = await page.evaluate(() => window.imageViewerChecks.stopLog());
    expect(crossed.zoom).toBeGreaterThan(1);
    expect(wheel.some((frame) => frame.zoom < 1)).toBe(true);
    expect(wheel.some((frame) => frame.zoom >= 1)).toBe(true);
    for (const frame of wheel) {
      const label = `frame at ${String(frame.zoom)}`;
      if (frame.zoom >= 1) {
        expect(frame.complete, label).toBe(true);
        expect(frame.smoothing, label).toBe(false);
        expect(frame.checks[0].reason, label).toBe("");
      } else {
        expect(frame.smoothing, label).toBe(true);
        if (frame.zoom <= 0.95) {
          expect(frame.checks[1].reason, label).toBe("");
        } else {
          expect(frame.checks[1].reason, label).toMatch(
            /^$|^no smoothed pixel$/,
          );
        }
      }
    }

    // A live change of the ratio from 1.5 to 1 at 100%.
    for (const key of ["0", "1"]) await page.keyboard.press(key);
    await bringIntoView(page, 1024, 1024);
    const cdp = await page.context().newCDPSession(page);
    await cdp.send("Emulation.setDeviceMetricsOverride", {
      width: 800,
      height: 600,
      deviceScaleFactor: 1,
      mobile: false,
    });
    // Headless Chromium changes the ratio under this override but raises
    // neither `resize` nor the ratio query's `change`, which a real screen
    // change does; the unit tests prove the viewer hears both. Raise the
    // `resize` here, so the real renderer redraws at the new ratio. A real
    // change raises both, one after the other, before the renderer applies
    // the first, so this raises it twice in one task.
    await page.evaluate(() => {
      window.dispatchEvent(new Event("resize"));
      window.dispatchEvent(new Event("resize"));
    });
    await expect.poll(async () => (await settled(page)).ratio).toBe(1);
    await expect(readout(page)).toHaveText("100%");
    const view = await bringIntoView(page, 1024, 1024);
    expect(view.zoom).toBeCloseTo(1, 9);
    // Playwright's screenshot sets its own ratio of 1.5 again, so this
    // check reads the renderer's canvas, which is what the screen shows.
    for (const rect of [regionAround(view, 1024, 1024), interiorRegion(view)]) {
      const result = await page.evaluate(
        (region: Rect) => window.imageViewerChecks.checkCanvas(region, "sharp"),
        rect,
      );
      expect(result.reason, `ratio 1 at ${JSON.stringify(rect)}`).toBe("");
      expect(new Set(result.runs)).toEqual(new Set([1]));
    }
  });

  test("Nova sees fine detail averaged at fit and full resolution load under an indicator", async ({
    page,
  }) => {
    test.setTimeout(300_000);
    await openImage(page, hugeImage.name, () =>
      png(hugeImage.width, hugeImage.height, huge),
    );
    await expand(page);
    let view = await settled(page);
    expect(view.zoom).toBeCloseTo(0.25, 9);

    // Every device pixel over the stripes, 8 device pixels in from their
    // edges, is mid grey: at fit, then at the new fit after a resize.
    const stripesAt = (at: View): Rect => {
      const a = windowPointOf(at, stripes.x, stripes.y);
      const b = windowPointOf(
        at,
        stripes.x + stripes.width,
        stripes.y + stripes.height,
      );
      const left = Math.ceil(a.x * at.ratio) + 8;
      const top = Math.ceil(a.y * at.ratio) + 8;
      return {
        x: left,
        y: top,
        width: Math.floor(b.x * at.ratio) - 8 - left,
        height: Math.floor(b.y * at.ratio) - 8 - top,
      };
    };
    let result = await checkScreenshot(page, stripesAt(view), "grey");
    expect(result.reason, "stripes at fit").toBe("");
    await page.setViewportSize({ width: 600, height: 600 });
    view = await settled(page);
    expect(view.zoom).toBeCloseTo(900 / 4800, 9);
    result = await checkScreenshot(page, stripesAt(view), "grey");
    expect(result.reason, "stripes at the new fit").toBe("");
    await page.setViewportSize({ width: 800, height: 600 });
    view = await settled(page);
    expect(view.zoom).toBeCloseTo(0.25, 9);

    // A cold zoom to 100%: each frame is either incomplete, smoothed and
    // under the indicator, or complete, sharp and without it; a complete
    // frame comes within 5 seconds.
    const centre: Rect = { x: 568, y: 418, width: 64, height: 64 };
    await page.evaluate((rect: Rect) => {
      window.imageViewerChecks.startLog([{ rect, mode: "auto" }]);
    }, centre);
    const pressed = await page.evaluate(() => performance.now());
    await page.keyboard.press("1");
    await expect
      .poll(
        () =>
          page.evaluate(() =>
            window.imageViewerChecks.log.some(
              (frame) => frame.zoom >= 1 && frame.complete,
            ),
          ),
        { timeout: 5_000, intervals: [50] },
      )
      .toBe(true);
    await settled(page);
    const frames = await page.evaluate(() =>
      window.imageViewerChecks.stopLog(),
    );
    const firstComplete = frames.find(
      (frame) => frame.zoom >= 1 && frame.complete,
    );
    expect(firstComplete).toBeDefined();
    expect((firstComplete?.time ?? Infinity) - pressed).toBeLessThanOrEqual(
      5_000,
    );
    for (const frame of frames.filter((each) => each.zoom >= 1)) {
      const label = `frame at ${String(frame.zoom)}, complete ${String(frame.complete)}`;
      if (frame.complete) {
        expect(frame.smoothing, label).toBe(false);
        expect(frame.loading, label).toBe(false);
        expect(frame.checks[0].reason, label).toBe("");
        expect(
          frame.checks[0].runs.every((run) => run === 1),
          label,
        ).toBe(true);
      } else {
        expect(frame.smoothing, label).toBe(true);
        expect(frame.loading, label).toBe(true);
        expect(frame.checks[0].reason, label).toMatch(/^$|^no smoothed pixel$/);
      }
    }
    await expect(readout(page)).toHaveText("100%");
    await expect(viewerDialog(page).getByRole("alert")).toHaveCount(0);

    // Tiles that fail for a while, as when the browser runs short of
    // canvas memory: each tile's canvas, which is not in the page, gets no
    // 2D context. A pan to the image's right edge needs tiles not yet cut.
    await page.evaluate(() => {
      const prototype = HTMLCanvasElement.prototype;
      const original = Reflect.get(prototype, "getContext") as (
        this: HTMLCanvasElement,
        ...args: unknown[]
      ) => RenderingContext | null;
      prototype.getContext = function (
        this: HTMLCanvasElement,
        ...args: unknown[]
      ) {
        if (
          document.documentElement.dataset.failTiles === "yes" &&
          !this.isConnected &&
          this.width <= 1024 &&
          this.height <= 1024
        ) {
          return null;
        }
        return original.apply(this, args);
      } as typeof prototype.getContext;
      document.documentElement.dataset.failTiles = "yes";
    });
    for (let press = 0; press < 20; press += 1) {
      await page.keyboard.press("ArrowRight");
    }
    const alert = viewerDialog(page).getByRole("alert");
    await expect(alert).toContainText(
      "This image could not be shown at full resolution.",
      { timeout: 10_000 },
    );
    await expect(readout(page)).toHaveText("100% · loading…");

    // Canvas memory is back: Retry asks again for the tiles that failed.
    await page.evaluate(() => {
      delete document.documentElement.dataset.failTiles;
    });
    await alert.getByRole("button", { name: "Retry" }).click();
    await expect(alert).toHaveCount(0);
    await expect(readout(page)).toHaveText("100%", { timeout: 5_000 });
    const retried = await settled(page);
    expect(retried.complete).toBe(true);
  });

  test("Nova opens a small image sharp at 100% from the press", async ({
    browser,
  }) => {
    test.setTimeout(120_000);
    const context = await browser.newContext({
      viewport: { width: 801, height: 601 },
      deviceScaleFactor: 1,
    });
    try {
      const page = await context.newPage();
      await installChecks(page);
      await openImage(page, small.name, () =>
        png(small.width, small.height, busy),
      );
      // At 100% the image lies from 0.5 to 800.5 across and 0.5 to 600.5
      // down: every device pixel wholly over it.
      const fitView: View = {
        zoom: 1,
        centre: { x: 400, y: 300 },
        smoothing: false,
        complete: true,
        width: 801,
        height: 601,
        ratio: 1,
      };
      await page.evaluate(
        ([rect, given]) => {
          window.imageViewerChecks.watchSharp(rect, given);
        },
        [{ x: 1, y: 1, width: 799, height: 599 }, fitView] as const,
      );
      await expand(page);
      await page.waitForTimeout(100);
      const results = await page.evaluate(() =>
        window.imageViewerChecks.stopSharp(),
      );
      expect(results.length).toBeGreaterThan(0);
      expect(results.filter((reason) => reason !== "")).toEqual([]);
      await expect(readout(page)).toHaveText("100%");
    } finally {
      await context.close();
    }
  });
});

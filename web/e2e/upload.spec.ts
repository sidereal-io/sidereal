import { existsSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { test, expect, type Page } from "@playwright/test";
import {
  busy,
  installChecks,
  png,
  settled,
  type OpeningFrame,
} from "./imageViewer.ts";

// The first-image journey, on the stack that `mise run e2e` makes for this
// run: Nova claims the instance, signs in, uploads a real PNG and JPEG in
// one pick, uploads the PNG's bytes again under another name and is told it
// is already there, and still sees exactly the two images after the runner
// restarts the server. Then Nova opens the PNG's asset page and reads its
// format, file size, height and width, before and after a reload. Last,
// Nova uploads a TIFF, which the browser cannot show itself, and sees it
// through its preview in the Library and on its page. The Rust process test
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
});

test("Nova opens an image's page, reads its facts, reloads it and goes back", async ({
  page,
}) => {
  const name = "nebula.png";
  const bytes = new Intl.NumberFormat("en-US").format(
    statSync(join(fixtures, name)).size,
  );
  // nebula.png is 32 by 24 pixels.
  const terms = ["Format", "File size", "Height", "Width"];
  const values = ["PNG", `${bytes} bytes`, "24 pixels", "32 pixels"];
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
  const terms = ["Format", "File size", "Height", "Width"];
  const values = ["TIFF", `${bytes} bytes`, "80 pixels", "120 pixels"];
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
  await expect(page.getByText(`${name} was uploaded.`)).toBeVisible();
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

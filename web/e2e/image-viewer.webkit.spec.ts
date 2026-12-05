import { test, expect, type Page } from "@playwright/test";
import {
  imagePointAt,
  installChecks,
  settled,
  windowPointOf,
} from "./imageViewer.ts";

// Safari's trackpad pinch in WebKit (task 4.4, issue #563). The Chromium
// run, which this project waits for, claimed the instance and uploaded the
// large image. Playwright cannot send a real trackpad pinch, so the check
// sends the gesture events WebKit would deliver to the element under the
// pinch's point, and checks what only the app's handler does: OpenSeadragon
// only cancels these events, it does not zoom on them. The unit tests in
// web/src/safariPinch.test.ts prove the handler cancels all three.
const name = "viewer-large.png";

test.use({ viewport: { width: 800, height: 600 }, deviceScaleFactor: 1 });

async function signIn(page: Page) {
  await page.getByLabel("Username").fill("nova");
  await page.getByLabel("Password").fill("correct-horse-battery");
  await page.getByRole("button", { name: "Sign in" }).click();
}

test("Nova pinches on a Safari trackpad and the image zooms around the pinch", async ({
  page,
}) => {
  await installChecks(page);
  await page.goto("/");
  await signIn(page);
  await page.getByRole("link", { name }).click();
  await expect(page).toHaveURL(/\/assets\/[0-9a-f-]{36}$/);
  const image = page.getByRole("img", { name });
  await expect
    .poll(() =>
      image.evaluate(
        (element: HTMLImageElement) =>
          element.complete && element.naturalWidth > 0,
      ),
    )
    .toBe(true);

  await page.getByRole("button", { name: "Expand" }).click();
  const viewer = page.locator("dialog.image-viewer[open]");
  await expect(viewer).toBeVisible();
  await expect(viewer.locator(".image-viewer-placeholder")).toHaveCount(0);
  await page.keyboard.press("1");
  const before = await settled(page);
  expect(before.zoom).toBeCloseTo(1, 9);

  // A pinch to 1.5 times at a point over the image.
  const at = { x: 500, y: 350 };
  const star = imagePointAt(before, at.x, at.y);
  await page.evaluate(({ x, y }) => {
    const target = document.elementFromPoint(x, y);
    if (!target) throw new Error("nothing under the pinch");
    for (const [type, scale] of [
      ["gesturestart", 1],
      ["gesturechange", 1.5],
      ["gestureend", 1.5],
    ] as const) {
      const event = new Event(type, { bubbles: true, cancelable: true });
      Object.assign(event, { scale, clientX: x, clientY: y });
      target.dispatchEvent(event);
    }
  }, at);
  const after = await settled(page);
  expect(after.zoom).toBeCloseTo(1.5, 9);
  await expect(viewer.locator(".viewer-zoom")).toHaveText("150%");
  const there = windowPointOf(after, star.x, star.y);
  expect(Math.abs(there.x - at.x)).toBeLessThanOrEqual(1);
  expect(Math.abs(there.y - at.y)).toBeLessThanOrEqual(1);
});

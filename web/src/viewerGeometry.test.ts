import { describe, expect, it } from "vitest";
import {
  clampCentre,
  clampZoom,
  cssScale,
  fitsAxis,
  fitZoom,
  maxZoom,
  placement,
  stepZoom,
  zoomText,
} from "./viewerGeometry.ts";

// Expected values come from the image-viewer spec's scenarios and from
// arithmetic on their numbers, not from the module's own formulas.

describe("100% is one image pixel per device pixel", () => {
  it("shows a 4,000-pixel image 2,000 CSS pixels wide at ratio 2", () => {
    expect(4000 * cssScale(1, 2)).toBe(2000);
  });

  it("shows a 3,000-pixel image 2,000 CSS pixels wide at ratio 1.5", () => {
    expect(3000 * cssScale(1, 1.5)).toBe(2000);
  });
});

describe("fit", () => {
  it("fits a 4,096 by 2,160 image to a 1,440 by 900 window by its width", () => {
    const window = { width: 1440, height: 900 };
    const image = { width: 4096, height: 2160 };
    const fit = fitZoom(window, image, 1);
    expect(image.width * cssScale(fit, 1)).toBeCloseTo(1440, 9);
    // Centred vertically: (900 - 2,160 × 1,440 / 4,096) / 2 = 70.3125.
    const at = placement({ x: 2048, y: 1080 }, fit, window, image, 1);
    expect(at.x).toBeCloseTo(0, 9);
    expect(at.y).toBeCloseTo(70.3125, 9);
  });

  it("fits an 800 by 600 image to a 1,440 by 900 window at 100%, not enlarged", () => {
    const fit = fitZoom(
      { width: 1440, height: 900 },
      { width: 800, height: 600 },
      1,
    );
    expect(fit).toBe(1);
    expect(zoomText(fit)).toBe("100%");
  });

  it("counts device pixels: a 1,600 by 1,200 image in 800 by 600 at ratio 1.5 fits at 75%", () => {
    expect(
      fitZoom({ width: 800, height: 600 }, { width: 1600, height: 1200 }, 1.5),
    ).toBe(0.75);
  });

  it("is limited by the tighter axis", () => {
    // A wide 3,200 by 200 image in 800 by 600 at ratio 1: 800 / 3,200.
    expect(
      fitZoom({ width: 800, height: 600 }, { width: 3200, height: 200 }, 1),
    ).toBe(0.25);
    // A tall 200 by 3,000 image: 600 / 3,000.
    expect(
      fitZoom({ width: 800, height: 600 }, { width: 200, height: 3000 }, 1),
    ).toBe(0.2);
  });
});

describe("the zoom stays between fit and 800%", () => {
  it("clamps below fit to fit and above 800% to 800%", () => {
    expect(clampZoom(0.1, 0.25)).toBe(0.25);
    expect(clampZoom(9, 0.25)).toBe(8);
    expect(clampZoom(3, 0.25)).toBe(3);
  });

  it("treats a zoom within 1e-9 of fit, 1 or 8 as that value", () => {
    expect(clampZoom(0.25 - 1e-10, 0.25)).toBe(0.25);
    expect(clampZoom(1 + 1e-10, 0.25)).toBe(1);
    expect(clampZoom(8 + 1e-10, 0.25)).toBe(8);
    expect(clampZoom(8 - 1e-10, 0.25)).toBe(8);
  });

  it("does not move a zoom further than 1e-9 from a limit", () => {
    expect(clampZoom(1 + 1e-6, 0.25)).toBe(1 + 1e-6);
  });

  it("changes nothing on - at fit or + at 800%", () => {
    expect(stepZoom(0.3, -1, 0.3)).toBe(0.3);
    expect(stepZoom(maxZoom, 1, 0.3)).toBe(8);
  });
});

describe("steps", () => {
  it("reads 141% one step in from 100%, not snapped", () => {
    const once = stepZoom(1, 1, 0.5);
    expect(zoomText(once)).toBe("141%");
    expect(once).toBeCloseTo(Math.SQRT2, 12);
    expect(once).not.toBe(1);
    expect(once).not.toBe(2);
  });

  it("doubles in two steps, exactly", () => {
    expect(stepZoom(stepZoom(1, 1, 0.5), 1, 0.5)).toBe(2);
    expect(zoomText(2)).toBe("200%");
  });

  it("stops at exactly 800% after six steps from 100%, and stays there", () => {
    let z = 1;
    for (let press = 0; press < 6; press += 1) z = stepZoom(z, 1, 0.5);
    expect(z).toBe(8);
    expect(stepZoom(z, 1, 0.5)).toBe(8);
  });

  it("steps out by √2 and stops at fit", () => {
    expect(stepZoom(2, -1, 0.5)).toBeCloseTo(Math.SQRT2, 12);
    expect(stepZoom(0.6, -1, 0.5)).toBe(0.5);
  });
});

describe("zoomText", () => {
  it("rounds to a whole-number percentage", () => {
    expect(zoomText(0.37)).toBe("37%");
    expect(zoomText(0.3515625)).toBe("35%");
    expect(zoomText(8)).toBe("800%");
  });
});

describe("fitsAxis", () => {
  it("fits when the zoomed length is at most the window's", () => {
    // 200 pixels at 200% and ratio 1 is 400 CSS pixels.
    expect(fitsAxis(200, 2, 600, 1)).toBe(true);
    expect(fitsAxis(200, 2, 400, 1)).toBe(true);
    expect(fitsAxis(200, 2, 399, 1)).toBe(false);
    // 1,600 pixels at 100% and ratio 2 is 800 CSS pixels.
    expect(fitsAxis(1600, 1, 800, 2)).toBe(true);
  });
});

describe("panning keeps the image on screen", () => {
  const window = { width: 800, height: 600 };
  const image = { width: 1600, height: 1200 };

  it("leaves a centre inside the limits alone", () => {
    expect(clampCentre({ x: 500, y: 400 }, 2, window, image, 1)).toEqual({
      x: 500,
      y: 400,
    });
  });

  it("clamps a centre moved past the left edge exactly to the edge", () => {
    // At 200% and ratio 1, half the window is 200 image pixels across and
    // 150 down; the left edge sits at the window's left edge at x = 200.
    const centre = clampCentre({ x: -500, y: 600 }, 2, window, image, 1);
    expect(centre).toEqual({ x: 200, y: 600 });
    expect(placement(centre, 2, window, image, 1).x).toBe(0);
  });

  it("clamps a centre moved past the right and bottom edges exactly to them", () => {
    const centre = clampCentre({ x: 5000, y: 5000 }, 2, window, image, 1);
    expect(centre).toEqual({ x: 1400, y: 1050 });
    const at = placement(centre, 2, window, image, 1);
    // Right edge at 800, bottom edge at 600.
    expect(at.x + at.width).toBe(800);
    expect(at.y + at.height).toBe(600);
  });

  it("works in device pixels at a ratio of 1.5", () => {
    // At 400% and ratio 1.5, half the window is 800 × 1.5 / 4 / 2 = 150
    // image pixels across.
    const centre = clampCentre({ x: 0, y: 600 }, 4, window, image, 1.5);
    expect(centre.x).toBe(150);
    expect(placement(centre, 4, window, image, 1.5).x).toBe(0);
  });

  it("keeps a fitting axis at the image's middle", () => {
    // A 3,200 by 200 image at 200% is 400 CSS pixels tall in a 600-pixel window.
    const wide = { width: 3200, height: 200 };
    const centre = clampCentre({ x: 1000, y: 0 }, 2, window, wide, 1);
    expect(centre).toEqual({ x: 1000, y: 100 });
    expect(placement(centre, 2, window, wide, 1).y).toBe(100);
  });

  it("centres both axes at fit", () => {
    const centre = clampCentre({ x: 10, y: 10 }, 0.5, window, image, 1);
    expect(centre).toEqual({ x: 800, y: 600 });
  });
});

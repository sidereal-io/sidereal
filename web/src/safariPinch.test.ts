import { afterEach, describe, expect, it, vi } from "vitest";
import { zoomOnSafariPinch } from "./safariPinch.ts";

// Safari's GestureEvent, which jsdom lacks: a cancelable event with the
// pinch's scale and point.
function gesture(
  type: "gesturestart" | "gesturechange" | "gestureend",
  fields: { scale?: number; clientX?: number; clientY?: number } = {},
): Event {
  const event = new Event(type, { bubbles: true, cancelable: true });
  return Object.assign(event, { scale: 1, clientX: 0, clientY: 0, ...fields });
}

function setup(zoom = 1) {
  const container = document.createElement("div");
  document.body.append(container);
  const renderer = {
    view: vi.fn(() => ({ zoom })),
    zoomTo: vi.fn<(zoom: number, at?: { x: number; y: number }) => void>(),
  };
  const stop = zoomOnSafariPinch(container, renderer);
  return { container, renderer, stop };
}

afterEach(() => {
  document.body.replaceChildren();
});

describe("Safari's trackpad pinch", () => {
  it("zooms to the starting zoom times the scale, around the pinch's point", () => {
    const { container, renderer } = setup(1);
    container.dispatchEvent(
      gesture("gesturestart", { clientX: 300, clientY: 200 }),
    );
    container.dispatchEvent(
      gesture("gesturechange", { scale: 1.5, clientX: 300, clientY: 200 }),
    );
    expect(renderer.zoomTo).toHaveBeenLastCalledWith(1.5, { x: 300, y: 200 });
  });

  it("scales from the zoom at the gesture's start, not from each step", () => {
    const { container, renderer } = setup(2);
    container.dispatchEvent(gesture("gesturestart"));
    container.dispatchEvent(
      gesture("gesturechange", { scale: 1.25, clientX: 10, clientY: 20 }),
    );
    container.dispatchEvent(
      gesture("gesturechange", { scale: 1.5, clientX: 10, clientY: 20 }),
    );
    expect(renderer.zoomTo.mock.calls).toEqual([
      [2.5, { x: 10, y: 20 }],
      [3, { x: 10, y: 20 }],
    ]);
  });

  it("cancels all three events itself", () => {
    const { container } = setup();
    const start = gesture("gesturestart");
    const change = gesture("gesturechange", { scale: 1.1 });
    const end = gesture("gestureend");
    container.dispatchEvent(start);
    container.dispatchEvent(change);
    container.dispatchEvent(end);
    expect(start.defaultPrevented).toBe(true);
    expect(change.defaultPrevented).toBe(true);
    expect(end.defaultPrevented).toBe(true);
  });

  it("asks nothing on the gesture's end", () => {
    const { container, renderer } = setup();
    container.dispatchEvent(gesture("gesturestart"));
    container.dispatchEvent(gesture("gestureend", { scale: 2 }));
    expect(renderer.zoomTo).not.toHaveBeenCalled();
  });

  it("stops listening once removed", () => {
    const { container, renderer, stop } = setup();
    stop();
    const change = gesture("gesturechange", { scale: 2 });
    container.dispatchEvent(gesture("gesturestart"));
    container.dispatchEvent(change);
    expect(renderer.zoomTo).not.toHaveBeenCalled();
    expect(change.defaultPrevented).toBe(false);
  });
});

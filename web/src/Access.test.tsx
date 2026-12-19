import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import Access from "./Access.tsx";
import accessCss from "./Access.css?raw";
import "./styles/tokens.css";
import { stubWebSocket, type FakeWebSocket } from "./testing/fakeWebSocket.ts";

type Answer = [status: number, body?: unknown, headers?: HeadersInit];

// Answer each "METHOD /path" request with its status, JSON body and headers.
// A request with no answer fails like a network error.
function stubServer(answers: Partial<Record<string, Answer>>) {
  const fetch = vi.fn((input: string, init?: RequestInit) => {
    const answer = answers[`${init?.method ?? "GET"} ${input}`];
    if (!answer) return Promise.reject(new TypeError("network error"));
    const [status, body, headers] = answer;
    return Promise.resolve(
      body === undefined
        ? new Response(null, { status, headers })
        : Response.json(body, { status, headers }),
    );
  });
  vi.stubGlobal("fetch", fetch);
  return fetch;
}

const button = (name: string) => screen.queryByRole("button", { name });

const signedOut: Record<string, Answer> = {
  "GET /api/claim": [200, { open: false }],
  "GET /api/session": [401, { error: "unauthenticated" }],
};

// jsdom applies stylesheets but does not resolve var(), so follow each var()
// to its value on :root, as a browser would. A semantic token is var() of a
// primitive, so the chain can be more than one step long.
function computed(element: Element, property: string): string {
  let value = getComputedStyle(element).getPropertyValue(property).trim();
  for (let step = 0; step < 10; step++) {
    const token = /^var\((--[\w-]+)\)$/.exec(value)?.[1];
    if (!token) return value;
    value = getComputedStyle(document.documentElement)
      .getPropertyValue(token)
      .trim();
  }
  throw new Error(`${property} does not resolve to a value`);
}

// The rgb() form a browser reports for a color.
function rgb(color: string): string {
  const probe = document.createElement("div");
  probe.style.color = color;
  return probe.style.color;
}

// Fill in the shown form and press its submit button.
async function submit(label: string) {
  const submitButton = await screen.findByRole("button", { name: label });
  fireEvent.change(screen.getByLabelText("Username"), {
    target: { value: "sam" },
  });
  fireEvent.change(screen.getByLabelText("Password"), {
    target: { value: "correct-horse-battery" },
  });
  fireEvent.click(submitButton);
}

let sockets: FakeWebSocket[];

beforeEach(() => {
  sockets = stubWebSocket();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("Access", () => {
  it("shows the claim form while the claim is open", async () => {
    stubServer({ "GET /api/claim": [200, { open: true }] });
    render(<Access />);
    await screen.findByRole("button", { name: "Claim" });
    expect(button("Sign in")).toBeNull();
    expect(button("Sign out")).toBeNull();
  });

  it("shows the sign-in form while signed out", async () => {
    stubServer({
      "GET /api/claim": [200, { open: false }],
      "GET /api/session": [401, { error: "unauthenticated" }],
    });
    render(<Access />);
    await screen.findByRole("button", { name: "Sign in" });
    expect(button("Claim")).toBeNull();
  });

  it("shows the username while signed in", async () => {
    stubServer({
      "GET /api/claim": [200, { open: false }],
      "GET /api/session": [200, { username: "sam", role: "admin" }],
    });
    render(<Access />);
    await screen.findByRole("button", { name: "Sign out" });
    screen.getByText("sam");
    expect(screen.queryByRole("textbox")).toBeNull();
  });

  it("shows nothing before the first answer", async () => {
    const fetch = vi.fn(() => new Promise<Response>(() => undefined));
    vi.stubGlobal("fetch", fetch);
    render(<Access />);
    await waitFor(() => {
      expect(fetch).toHaveBeenCalled();
    });
    expect(screen.queryAllByRole("button")).toEqual([]);
    expect(screen.queryByText("Something went wrong")).toBeNull();
  });

  it("shows a failure when the claim state is unavailable", async () => {
    stubServer({ "GET /api/claim": [503, { error: "unavailable" }] });
    render(<Access />);
    await screen.findByText("Something went wrong");
    expect(screen.queryAllByRole("button")).toEqual([]);
  });

  it("shows a failure when the session check cannot reach the server", async () => {
    stubServer({ "GET /api/claim": [200, { open: false }] });
    render(<Access />);
    await screen.findByText("Something went wrong");
    expect(screen.queryAllByRole("button")).toEqual([]);
  });

  it("sends the typed credentials with a claim", async () => {
    const fetch = stubServer({
      "GET /api/claim": [200, { open: true }],
      "POST /api/claim": [201, { username: "sam", role: "admin" }],
    });
    render(<Access />);
    await submit("Claim");
    await waitFor(() => {
      expect(fetch).toHaveBeenCalledWith(
        "/api/claim",
        expect.objectContaining({ method: "POST" }),
      );
    });
    const init = fetch.mock.calls.find(
      ([, init]) => init?.method === "POST",
    )?.[1];
    expect(typeof init?.body === "string" && JSON.parse(init.body)).toEqual({
      username: "sam",
      password: "correct-horse-battery",
    });
  });

  it("moves to the sign-in form after a claim", async () => {
    stubServer({
      "GET /api/claim": [200, { open: true }],
      "POST /api/claim": [201, { username: "sam", role: "admin" }],
    });
    render(<Access />);
    await submit("Claim");
    await screen.findByRole("button", { name: "Sign in" });
  });

  it("shows a fixed message when a sign-in is refused", async () => {
    stubServer({
      ...signedOut,
      "POST /api/session": [401, { error: "<b>nope</b>" }],
    });
    render(<Access />);
    await submit("Sign in");
    await screen.findByText("Invalid username or password");
    screen.getByRole("button", { name: "Sign in" });
    expect(document.body.textContent).not.toContain("nope");
  });

  it("shows a failure when a sign-in meets an unexpected status", async () => {
    stubServer({
      ...signedOut,
      "POST /api/session": [503, { error: "unavailable" }],
    });
    render(<Access />);
    await submit("Sign in");
    await screen.findByText("Something went wrong");
    screen.getByRole("button", { name: "Sign in" });
  });

  describe("a limited sign-in", () => {
    const limited = (headers?: HeadersInit) => {
      stubServer({
        ...signedOut,
        "POST /api/session": [429, { error: "<b>nope</b>" }, headers],
      });
    };

    it("shows the wait in seconds and keeps the form usable", async () => {
      limited({ "Retry-After": "30" });
      render(<Access />);
      await submit("Sign in");
      await screen.findByText(
        "Too many failed sign-ins. Try again in 30 seconds.",
      );
      expect(button("Sign in")?.hasAttribute("disabled")).toBe(false);
      expect(document.body.textContent).not.toContain("nope");
    });

    it.each([
      ["1", "1 second"],
      ["59", "59 seconds"],
      ["60", "1 minute"],
      ["61", "2 minutes"],
      ["3300", "55 minutes"],
    ])("shows Retry-After: %s as %s", async (retryAfter, wait) => {
      limited({ "Retry-After": retryAfter });
      render(<Access />);
      await submit("Sign in");
      await screen.findByText(
        `Too many failed sign-ins. Try again in ${wait}.`,
      );
    });

    it.each([
      ["missing", undefined],
      ["a fraction", { "Retry-After": "1.5" }],
      ["negative", { "Retry-After": "-3" }],
      ["a date", { "Retry-After": "Wed, 11 Nov 2026 07:28:00 GMT" }],
    ])("shows a wait of later when Retry-After is %s", async (_, headers) => {
      limited(headers);
      render(<Access />);
      await submit("Sign in");
      await screen.findByText("Too many failed sign-ins. Try again later.");
      screen.getByRole("button", { name: "Sign in" });
    });

    it("leaves a limited claim to the usual failure", async () => {
      stubServer({
        "GET /api/claim": [200, { open: true }],
        "POST /api/claim": [429, { error: "too many attempts" }],
      });
      render(<Access />);
      await submit("Claim");
      await screen.findByText("Something went wrong");
    });
  });

  it("shows the username after a sign-in", async () => {
    stubServer({
      ...signedOut,
      "POST /api/session": [200, { username: "sam", role: "admin" }],
    });
    render(<Access />);
    await submit("Sign in");
    await screen.findByRole("button", { name: "Sign out" });
    screen.getByText("sam");
  });

  it("moves to the sign-in form after a sign-out", async () => {
    stubServer({
      "GET /api/claim": [200, { open: false }],
      "GET /api/session": [200, { username: "sam", role: "admin" }],
      "DELETE /api/session": [204],
    });
    render(<Access />);
    fireEvent.click(await screen.findByRole("button", { name: "Sign out" }));
    await screen.findByRole("button", { name: "Sign in" });
  });

  it("shows the library while signed in", async () => {
    stubServer({
      "GET /api/claim": [200, { open: false }],
      "GET /api/session": [200, { username: "sam", role: "admin" }],
      "GET /api/assets": [
        200,
        {
          assets: [
            {
              id: "a1",
              kind: "image",
              name: "nebula.png",
              current_version_id: "v1",
              media_type: "image/png",
              original_url: "/api/assets/a1/original",
              preview_url: null,
              processing: "satisfied",
            },
          ],
        },
      ],
    });
    render(<Access />);
    await screen.findByRole("img", { name: "nebula.png" });
    screen.getByText("sam");
  });

  it("moves to the sign-in form when the library finds the session ended", async () => {
    stubServer({
      "GET /api/claim": [200, { open: false }],
      "GET /api/session": [200, { username: "sam", role: "admin" }],
      "GET /api/assets": [401, { error: "unauthenticated" }],
    });
    render(<Access />);
    await screen.findByRole("button", { name: "Sign in" });
    expect(screen.queryByRole("region", { name: "Library" })).toBeNull();
  });

  it("hides the library on sign-out, and its late answer shows nothing", async () => {
    let answerList: (response: Response) => void = () => undefined;
    const list = new Promise<Response>((resolve) => {
      answerList = resolve;
    });
    const answers: Partial<Record<string, Answer>> = {
      "GET /api/claim": [200, { open: false }],
      "GET /api/session": [200, { username: "sam", role: "admin" }],
      "DELETE /api/session": [204],
    };
    vi.stubGlobal(
      "fetch",
      vi.fn((input: string, init?: RequestInit) => {
        if (input === "/api/assets") return list;
        const answer = answers[`${init?.method ?? "GET"} ${input}`];
        if (!answer) return Promise.reject(new TypeError("network error"));
        const [status, body] = answer;
        return Promise.resolve(
          body === undefined
            ? new Response(null, { status })
            : Response.json(body, { status }),
        );
      }),
    );
    render(<Access />);
    await screen.findByText("Loading the library…");
    fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
    await screen.findByRole("button", { name: "Sign in" });
    await act(async () => {
      answerList(
        Response.json({
          assets: [
            {
              id: "a1",
              kind: "image",
              name: "nebula.png",
              current_version_id: "v1",
              media_type: "image/png",
              original_url: "/api/assets/a1/original",
              preview_url: null,
              processing: "satisfied",
            },
          ],
        }),
      );
      await list;
    });
    expect(screen.queryByText("nebula.png")).toBeNull();
    expect(screen.queryByRole("region", { name: "Library" })).toBeNull();
  });

  describe("at an asset page address", () => {
    const id = "0b6f3c2e-8d1a-4f7b-9c3e-2a5d6e7f8091";
    const address = `/assets/${id}`;
    const nebula = {
      asset: {
        id,
        kind: "image",
        name: "nebula.png",
        current_version_id: "7d2c9e10-1f3a-4b5c-8d6e-9f0a1b2c3d4e",
        original_url: `/api/assets/${id}/original`,
        preview_url: null,
        processing: "satisfied",
        processing_messages: [],
        media_type: "image/png",
        facets: [
          {
            name: "image.file-size",
            label: "File size",
            type: "count",
            value: 1234567,
            unit: "bytes",
          },
        ],
      },
    };

    beforeEach(() => {
      history.replaceState(null, "", address);
    });

    afterEach(() => {
      history.replaceState(null, "", "/");
    });

    it("shows a signed-out visitor the sign-in form and nothing of the Asset, then the page after sign-in", async () => {
      const fetch = stubServer({
        ...signedOut,
        "POST /api/session": [200, { username: "sam", role: "admin" }],
        [`GET /api/assets/${id}`]: [200, nebula],
      });
      render(<Access />);
      await screen.findByRole("button", { name: "Sign in" });
      expect(fetch).not.toHaveBeenCalledWith(
        `/api/assets/${id}`,
        expect.anything(),
      );
      expect(screen.queryByText("nebula.png")).toBeNull();
      await submit("Sign in");
      await screen.findByRole("heading", { name: "nebula.png" });
      screen.getByText("1,234,567 bytes");
      expect(location.pathname).toBe(address);
    });

    it("shows the sign-in form and keeps the address when the session is lost, then the page again", async () => {
      const answers: Record<string, Answer> = {
        "GET /api/claim": [200, { open: false }],
        "GET /api/session": [200, { username: "sam", role: "admin" }],
        "POST /api/session": [200, { username: "sam", role: "admin" }],
        [`GET /api/assets/${id}`]: [401, { error: "unauthenticated" }],
      };
      stubServer(answers);
      render(<Access />);
      await screen.findByRole("button", { name: "Sign in" });
      expect(screen.queryByRole("article", { name: "Asset" })).toBeNull();
      expect(location.pathname).toBe(address);
      answers[`GET /api/assets/${id}`] = [200, nebula];
      await submit("Sign in");
      await screen.findByRole("heading", { name: "nebula.png" });
    });

    it("hides the asset page on sign-out, and its late answer shows nothing", async () => {
      let answerAsset: (response: Response) => void = () => undefined;
      const pending = new Promise<Response>((resolve) => {
        answerAsset = resolve;
      });
      const answers: Partial<Record<string, Answer>> = {
        "GET /api/claim": [200, { open: false }],
        "GET /api/session": [200, { username: "sam", role: "admin" }],
        "DELETE /api/session": [204],
      };
      vi.stubGlobal(
        "fetch",
        vi.fn((input: string, init?: RequestInit) => {
          if (input === `/api/assets/${id}`) return pending;
          const answer = answers[`${init?.method ?? "GET"} ${input}`];
          if (!answer) return Promise.reject(new TypeError("network error"));
          const [status, body] = answer;
          return Promise.resolve(
            body === undefined
              ? new Response(null, { status })
              : Response.json(body, { status }),
          );
        }),
      );
      render(<Access />);
      await screen.findByText("Loading the image…");
      fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
      await screen.findByRole("button", { name: "Sign in" });
      await act(async () => {
        answerAsset(Response.json(nebula));
        await pending;
      });
      expect(screen.queryByText("nebula.png")).toBeNull();
      expect(screen.queryByRole("img")).toBeNull();
    });
  });

  it("uses no primitive whose role has a semantic token", () => {
    expect(
      accessCss.match(
        /var\(--sr-(violet-600|white|obsidian-100|obsidian-400|obsidian-800)\)/g,
      ),
    ).toBeNull();
  });

  it("styles the submit button from the tokens", async () => {
    stubServer({ "GET /api/claim": [200, { open: true }] });
    render(<Access />);
    const submitButton = await screen.findByRole("button", { name: "Claim" });
    expect(rgb(computed(submitButton, "background-color"))).toBe(
      "rgb(124, 58, 237)",
    );
    expect(computed(submitButton, "border-radius")).toBe("4px");
  });

  describe("a pick while the session ends", () => {
    // A request that answers, or fails like a network error, only when the
    // test says so.
    function held() {
      let answer: (response: Response) => void = () => undefined;
      let fail: () => void = () => undefined;
      const promise = new Promise<Response>((resolve, reject) => {
        answer = resolve;
        fail = () => {
          reject(new TypeError("network error"));
        };
      });
      return { promise, answer, fail };
    }

    type Held = ReturnType<typeof held>;

    // A server where sam is signed in, the list is empty, and every upload
    // and sign-out waits for the test. Signed out, it starts at the sign-in
    // form, and every sign-in waits for the test too.
    function heldServer({ signedIn = true } = {}) {
      const uploads: (Held & { name: string })[] = [];
      const signIns: Held[] = [];
      const signOuts: (Held & { signal: AbortSignal | null | undefined })[] =
        [];
      const fetch = vi.fn((input: string, init?: RequestInit) => {
        const key = `${init?.method ?? "GET"} ${input}`;
        if (key === "POST /api/assets") {
          const file = (init?.body as FormData).get("file") as File;
          const request = { ...held(), name: file.name };
          uploads.push(request);
          return request.promise;
        }
        if (!signedIn && key === "GET /api/session") {
          return Promise.resolve(
            Response.json({ error: "unauthenticated" }, { status: 401 }),
          );
        }
        if (!signedIn && key === "POST /api/session") {
          const request = held();
          signIns.push(request);
          return request.promise;
        }
        if (key === "DELETE /api/session") {
          const request = { ...held(), signal: init?.signal };
          signOuts.push(request);
          return request.promise;
        }
        const answer = {
          "GET /api/claim": [200, { open: false }],
          "GET /api/session": [200, { username: "sam", role: "admin" }],
          "POST /api/session": [200, { username: "sam", role: "admin" }],
          "GET /api/assets": [200, { assets: [] }],
        }[key] as Answer | undefined;
        if (!answer) return Promise.reject(new TypeError("network error"));
        return Promise.resolve(Response.json(answer[1], { status: answer[0] }));
      });
      vi.stubGlobal("fetch", fetch);
      const lists = () =>
        fetch.mock.calls.filter(
          ([url, init]) => url === "/api/assets" && !init?.method,
        ).length;
      const sent = () => uploads.map((request) => request.name);
      const upload = (index: number) => {
        const request = uploads.at(index);
        if (!request) throw new Error(`upload ${String(index)} was not sent`);
        return request;
      };
      const signOut = (index = 0) => {
        const request = signOuts.at(index);
        if (!request) throw new Error("no sign-out was sent");
        return request;
      };
      const signIn = (index: number) => {
        const request = signIns.at(index);
        if (!request) throw new Error(`sign-in ${String(index)} was not sent`);
        return request;
      };
      return { lists, sent, upload, signOut, signIn };
    }

    const saved = () => Response.json({}, { status: 201 });

    function pick(...names: string[]) {
      const input =
        document.querySelector<HTMLInputElement>('input[type="file"]');
      if (!input) throw new Error("no file input");
      const files = names.map(
        (name) => new File(["x"], name, { type: "image/png" }),
      );
      fireEvent.change(input, { target: { files } });
    }

    const lines = () =>
      Array.from(
        screen
          .queryByRole("list", { name: "Uploads" })
          ?.querySelectorAll("li") ?? [],
        (item) => item.textContent,
      );

    async function signedInAsSam() {
      render(<Access />);
      await screen.findByText("No images yet. Upload an image to start.");
    }

    // Nova picks the files and presses Sign out while the first one is on
    // its way; then the first file is saved while the sign-out is pending.
    async function signOutAfterFirstSaved(
      server: ReturnType<typeof heldServer>,
      names: string[],
    ) {
      await signedInAsSam();
      pick(...names);
      await waitFor(() => {
        expect(server.sent()).toEqual([names[0]]);
      });
      fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
      const lists = server.lists();
      await act(async () => {
        server.upload(0).answer(saved());
        await server.upload(0).promise;
      });
      await waitFor(() => {
        expect(server.sent()).toEqual(names.slice(0, 2));
        expect(server.lists()).toBe(lists + 1);
      });
    }

    it("sends no more files once a sign-out answers, even in the same step as an upload", async () => {
      const server = heldServer();
      await signOutAfterFirstSaved(server, ["a.png", "b.png", "c.png"]);
      const lists = server.lists();
      await act(async () => {
        server.signOut().answer(new Response(null, { status: 204 }));
        server.upload(1).answer(saved());
        await server.upload(1).promise;
      });
      await screen.findByRole("button", { name: "Sign in" });
      expect(screen.queryByRole("region", { name: "Library" })).toBeNull();
      expect(lines()).toEqual([]);
      expect(server.sent()).toEqual(["a.png", "b.png"]);
      expect(server.lists()).toBe(lists);
    });

    it("shows nothing for an upload that answers after the sign-out", async () => {
      const server = heldServer();
      await signOutAfterFirstSaved(server, ["a.png", "b.png", "c.png"]);
      const lists = server.lists();
      await act(async () => {
        server.signOut().answer(new Response(null, { status: 204 }));
        await server.signOut().promise;
      });
      await screen.findByRole("button", { name: "Sign in" });
      await act(async () => {
        server.upload(1).answer(saved());
        await server.upload(1).promise;
      });
      expect(screen.queryByRole("region", { name: "Library" })).toBeNull();
      expect(document.body.textContent).not.toContain("b.png");
      expect(server.sent()).toEqual(["a.png", "b.png"]);
      expect(server.lists()).toBe(lists);
    });

    it("sends no more files once the events socket ends the session", async () => {
      const server = heldServer();
      await signedInAsSam();
      pick("a.png", "b.png");
      await waitFor(() => {
        expect(server.sent()).toEqual(["a.png"]);
      });
      // Both in one act scope, so React has not yet unmounted the Library
      // when the upload loop sees the answer.
      await act(async () => {
        sockets.at(0)?.serverClose(1008);
        server.upload(0).answer(saved());
        await server.upload(0).promise;
      });
      await screen.findByRole("button", { name: "Sign in" });
      expect(server.sent()).toEqual(["a.png"]);
    });

    it.each([
      [
        "answers 500",
        (request: Held) => {
          request.answer(new Response(null, { status: 500 }));
        },
      ],
      [
        "gets no answer",
        (request: Held) => {
          request.fail();
        },
      ],
    ])("goes on with the pick when the sign-out %s", async (_, end) => {
      const server = heldServer();
      await signedInAsSam();
      pick("a.png", "b.png");
      await waitFor(() => {
        expect(server.sent()).toEqual(["a.png"]);
      });
      fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
      await act(async () => {
        end(server.signOut());
        await server.signOut().promise.catch(() => undefined);
      });
      await screen.findByText("Something went wrong");
      await act(async () => {
        server.upload(0).answer(saved());
        await server.upload(0).promise;
      });
      await waitFor(() => {
        expect(server.sent()).toEqual(["a.png", "b.png"]);
      });
      await act(async () => {
        server.upload(1).answer(saved());
        await server.upload(1).promise;
      });
      await screen.findByText("b.png was uploaded.");
      expect(lines()).toEqual(["a.png was uploaded.", "b.png was uploaded."]);
      screen.getByRole("region", { name: "Library" });
      screen.getByText("Something went wrong");
    });

    it("ends the pick at a 401 after a sign-out with no answer", async () => {
      const server = heldServer();
      await signedInAsSam();
      pick("a.png", "b.png", "c.png");
      await waitFor(() => {
        expect(server.sent()).toEqual(["a.png"]);
      });
      fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
      await act(async () => {
        server.signOut().fail();
        await server.signOut().promise.catch(() => undefined);
      });
      await screen.findByText("Something went wrong");
      await act(async () => {
        server.upload(0).answer(saved());
        await server.upload(0).promise;
      });
      await waitFor(() => {
        expect(server.sent()).toEqual(["a.png", "b.png"]);
      });
      await act(async () => {
        server
          .upload(1)
          .answer(Response.json({ error: "unauthenticated" }, { status: 401 }));
        await server.upload(1).promise;
      });
      await screen.findByRole("button", { name: "Sign in" });
      expect(server.sent()).toEqual(["a.png", "b.png"]);
    });

    // Nova presses Sign out, and the events socket ends the session before
    // the sign-out answers. Then Nova signs in again.
    async function signInAgainBeforeTheSignOutAnswers(
      server: ReturnType<typeof heldServer>,
    ) {
      await signedInAsSam();
      pick("a.png", "b.png");
      await waitFor(() => {
        expect(server.sent()).toEqual(["a.png"]);
      });
      fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
      act(() => {
        sockets.at(0)?.serverClose(1008);
      });
      await submit("Sign in");
      await screen.findByText("No images yet. Upload an image to start.");
    }

    it("lets a late sign-out answer leave the next sign-in alone", async () => {
      const server = heldServer();
      await signInAgainBeforeTheSignOutAnswers(server);
      pick("c.png", "d.png");
      await waitFor(() => {
        expect(server.sent()).toEqual(["a.png", "c.png"]);
      });
      await act(async () => {
        server.signOut().answer(new Response(null, { status: 204 }));
        await server.signOut().promise;
      });
      await act(async () => {
        server.upload(1).answer(saved());
        await server.upload(1).promise;
      });
      await waitFor(() => {
        expect(server.sent()).toEqual(["a.png", "c.png", "d.png"]);
      });
      await act(async () => {
        server.upload(2).answer(saved());
        await server.upload(2).promise;
      });
      await screen.findByText("d.png was uploaded.");
      expect(lines()).toEqual(["c.png was uploaded.", "d.png was uploaded."]);
      screen.getByRole("region", { name: "Library" });
      expect(screen.queryByText("Something went wrong")).toBeNull();
    });

    // The browser applies a cancelled request's answer to no cookie, so the
    // old sign-out cannot clear the cookie of the next sign-in.
    it("cancels a pending sign-out once its signed-in view has ended", async () => {
      const server = heldServer();
      await signedInAsSam();
      fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
      await waitFor(() => {
        expect(server.signOut().signal?.aborted).toBe(false);
      });
      act(() => {
        sockets.at(0)?.serverClose(1008);
      });
      await screen.findByRole("button", { name: "Sign in" });
      expect(server.signOut().signal?.aborted).toBe(true);
    });

    it("shows no notice for a late failed sign-out", async () => {
      const server = heldServer();
      await signInAgainBeforeTheSignOutAnswers(server);
      await act(async () => {
        server.signOut().answer(new Response(null, { status: 500 }));
        await server.signOut().promise;
      });
      screen.getByRole("region", { name: "Library" });
      expect(screen.queryByText("Something went wrong")).toBeNull();
    });

    const sam = () =>
      Response.json({ username: "sam", role: "admin" }, { status: 200 });

    // Two presses of Sign in before either answers. The first answer shows
    // the Library, and Nova picks a.png and b.png before the second answers.
    async function pickBeforeTheSecondSignIn(
      server: ReturnType<typeof heldServer>,
    ) {
      render(<Access />);
      await submit("Sign in");
      fireEvent.click(screen.getByRole("button", { name: "Sign in" }));
      await waitFor(() => {
        server.signIn(1);
      });
      await act(async () => {
        server.signIn(0).answer(sam());
        await server.signIn(0).promise;
      });
      await screen.findByText("No images yet. Upload an image to start.");
      pick("a.png", "b.png");
      await waitFor(() => {
        expect(server.sent()).toEqual(["a.png"]);
      });
    }

    it("stops a pick on sign-out after a second sign-in answers", async () => {
      const server = heldServer({ signedIn: false });
      await pickBeforeTheSecondSignIn(server);
      await act(async () => {
        server.signIn(1).answer(sam());
        await server.signIn(1).promise;
      });
      fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
      await act(async () => {
        server.signOut().answer(new Response(null, { status: 204 }));
        server.upload(0).answer(saved());
        await server.upload(0).promise;
      });
      await screen.findByRole("button", { name: "Sign in" });
      expect(server.sent()).toEqual(["a.png"]);
    });

    // The sign-out ends the first view's session, and the second sign-in
    // answers before React shows the sign-in form.
    it("gives a sign-in that answers with the sign-out a fresh Library", async () => {
      const server = heldServer({ signedIn: false });
      await pickBeforeTheSecondSignIn(server);
      fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
      // A body that reads at once, so both answers land before React
      // renders again.
      const samAtOnce = {
        status: 200,
        json: () => Promise.resolve({ username: "sam", role: "admin" }),
      } as Response;
      await act(async () => {
        server.signOut().answer(new Response(null, { status: 204 }));
        server.signIn(1).answer(samAtOnce);
        await server.signOut().promise;
        await server.signIn(1).promise;
      });
      await screen.findByText("No images yet. Upload an image to start.");
      expect(lines()).toEqual([]);
      expect(
        screen.getByRole("button", { name: "Upload" }).hasAttribute("disabled"),
      ).toBe(false);
    });

    it("gives a new sign-in a fresh session signal", async () => {
      const server = heldServer();
      await signedInAsSam();
      fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
      await act(async () => {
        server.signOut().answer(new Response(null, { status: 204 }));
        await server.signOut().promise;
      });
      await submit("Sign in");
      await screen.findByText("No images yet. Upload an image to start.");
      pick("c.png", "d.png");
      await waitFor(() => {
        expect(server.sent()).toEqual(["c.png"]);
      });
      await act(async () => {
        server.upload(0).answer(saved());
        await server.upload(0).promise;
      });
      await waitFor(() => {
        expect(server.sent()).toEqual(["c.png", "d.png"]);
      });
    });
  });

  describe("the events socket", () => {
    const signedIn: Record<string, Answer> = {
      "GET /api/claim": [200, { open: false }],
      "GET /api/session": [200, { username: "sam", role: "admin" }],
      "DELETE /api/session": [204],
    };

    // Waits for testing-library still need time to pass, so fake timers
    // also move with the clock.
    beforeEach(() => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
    });

    const sessionAsks = (fetch: ReturnType<typeof stubServer>) =>
      fetch.mock.calls.filter(
        ([url, init]) => url === "/api/session" && !init?.method,
      ).length;

    // shouldAdvanceTime lets the fake clock run on with real time, so on a
    // busy machine a check at a fixed fake time can come after the ask.
    // Record when each ask goes out on that clock instead.
    function sessionAskTimes(fetch: ReturnType<typeof stubServer>) {
      const times: number[] = [];
      const answer = fetch.getMockImplementation();
      if (!answer) throw new Error("the stub server has no answers");
      fetch.mockImplementation((input, init) => {
        if (input === "/api/session" && !init?.method) times.push(Date.now());
        return answer(input, init);
      });
      return times;
    }

    const theSocket = () => {
      expect(sockets).toHaveLength(1);
      const socket = sockets.at(0);
      if (!socket) throw new Error("no socket was opened");
      return socket;
    };

    // findByRole resolves once the button is in the DOM, but React opens or
    // closes the socket later, in an effect. On a busy machine the test
    // would check the socket before that effect runs, so let React finish
    // its pending effects first.
    async function findSettled(...query: Parameters<typeof screen.findByRole>) {
      const element = await screen.findByRole(...query);
      await act(async () => {});
      return element;
    }

    async function showingSam(answers: Record<string, Answer>) {
      const fetch = stubServer(answers);
      render(<Access />);
      await findSettled("button", { name: "Sign out" });
      return fetch;
    }

    it("opens one socket to /api/events after a sign-in", async () => {
      stubServer({
        ...signedOut,
        "POST /api/session": [200, { username: "sam", role: "admin" }],
      });
      render(<Access />);
      expect(sockets).toHaveLength(0);
      await submit("Sign in");
      await findSettled("button", { name: "Sign out" });
      expect(theSocket().url).toBe(`ws://${location.host}/api/events`);
    });

    it("opens no socket while signed out", async () => {
      stubServer(signedOut);
      render(<Access />);
      await findSettled("button", { name: "Sign in" });
      await vi.advanceTimersByTimeAsync(120_000);
      expect(sockets).toHaveLength(0);
    });

    it("closes the socket on sign-out and opens no other", async () => {
      await showingSam({ ...signedIn });
      const socket = theSocket();
      fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
      await findSettled("button", { name: "Sign in" });
      expect(socket.closed).toBe(true);
      await vi.advanceTimersByTimeAsync(120_000);
      expect(sockets).toHaveLength(1);
    });

    it("shows the sign-in form with no message on a 1008 close", async () => {
      await showingSam({ ...signedIn });
      act(() => {
        theSocket().serverClose(1008);
      });
      await findSettled("button", { name: "Sign in" });
      expect(button("Sign out")).toBeNull();
      expect(document.querySelector(".access-message")).toBeNull();
      await vi.advanceTimersByTimeAsync(120_000);
      expect(sockets).toHaveLength(1);
    });

    it("keeps showing sam after another close, and reopens on a 200", async () => {
      const fetch = await showingSam({ ...signedIn });
      const asks = sessionAskTimes(fetch);
      let closedAt = 0;
      act(() => {
        closedAt = Date.now();
        theSocket().serverClose(1006);
      });
      screen.getByText("sam");
      await vi.advanceTimersByTimeAsync(5_000);
      await waitFor(() => {
        expect(sockets).toHaveLength(2);
      });
      expect(asks).toHaveLength(1);
      expect(asks.at(0)).toBeGreaterThanOrEqual(closedAt + 5_000);
      screen.getByText("sam");
    });

    it("shows the sign-in form when the ask after a close answers 401", async () => {
      const answers = { ...signedIn };
      await showingSam(answers);
      answers["GET /api/session"] = [401, { error: "unauthenticated" }];
      act(() => {
        theSocket().serverClose(1006);
      });
      await vi.advanceTimersByTimeAsync(5_000);
      await findSettled("button", { name: "Sign in" });
      expect(sockets).toHaveLength(1);
    });

    it("keeps showing sam while the database is down after a 1011 close", async () => {
      const answers = { ...signedIn };
      const fetch = await showingSam(answers);
      answers["GET /api/session"] = [503, { error: "unavailable" }];
      act(() => {
        theSocket().serverClose(1011);
      });
      await vi.advanceTimersByTimeAsync(5_000);
      expect(sessionAsks(fetch)).toBe(2);
      screen.getByText("sam");
      expect(sockets).toHaveLength(1);
      answers["GET /api/session"] = [200, { username: "sam", role: "admin" }];
      await vi.advanceTimersByTimeAsync(5_000);
      await waitFor(() => {
        expect(sockets).toHaveLength(2);
      });
      expect(sessionAsks(fetch)).toBe(3);
      screen.getByText("sam");
      expect(button("Sign in")).toBeNull();
    });

    it("treats a socket silent for 60 s as closed", async () => {
      const fetch = await showingSam({ ...signedIn });
      const socket = theSocket();
      await vi.advanceTimersByTimeAsync(60_000);
      expect(socket.closed).toBe(true);
      await vi.advanceTimersByTimeAsync(5_000);
      expect(sessionAsks(fetch)).toBe(2);
    });

    it("signing out during the wait sends no ask and opens no socket", async () => {
      const fetch = await showingSam({ ...signedIn });
      act(() => {
        theSocket().serverClose(1006);
      });
      await vi.advanceTimersByTimeAsync(2_000);
      fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
      await findSettled("button", { name: "Sign in" });
      await vi.advanceTimersByTimeAsync(120_000);
      expect(sessionAsks(fetch)).toBe(1);
      expect(sockets).toHaveLength(1);
    });
  });

  describe("the Library feed", () => {
    // A request that answers only when the test says so.
    function held() {
      let answer: (response: Response) => void = () => undefined;
      const promise = new Promise<Response>((resolve) => {
        answer = resolve;
      });
      return { promise, answer };
    }

    type Held = ReturnType<typeof held>;

    // A server where sam starts signed out, and every sign-in, sign-out and
    // list request waits for the test.
    function raceServer() {
      const signIns: Held[] = [];
      const signOuts: Held[] = [];
      const lists: Held[] = [];
      vi.stubGlobal(
        "fetch",
        vi.fn((input: string, init?: RequestInit) => {
          const key = `${init?.method ?? "GET"} ${input}`;
          const queue =
            key === "POST /api/session"
              ? signIns
              : key === "DELETE /api/session"
                ? signOuts
                : key === "GET /api/assets"
                  ? lists
                  : null;
          if (queue) {
            const request = held();
            queue.push(request);
            return request.promise;
          }
          const answer = {
            "GET /api/claim": [200, { open: false }],
            "GET /api/session": [401, { error: "unauthenticated" }],
          }[key] as Answer | undefined;
          if (!answer) return Promise.reject(new TypeError("network error"));
          return Promise.resolve(
            Response.json(answer[1], { status: answer[0] }),
          );
        }),
      );
      const at = (queue: Held[], index: number) => {
        const request = queue.at(index);
        if (!request) throw new Error(`request ${String(index)} was not sent`);
        return request;
      };
      return {
        signIn: (index: number) => at(signIns, index),
        signOut: () => at(signOuts, 0),
        list: (index: number) => at(lists, index),
        lists,
      };
    }

    const asset = (id: string, name: string, processing = "pending") => ({
      id,
      kind: "image",
      name,
      current_version_id: `${id}-v`,
      media_type: "image/png",
      original_url: `/api/assets/${id}/original`,
      preview_url: null,
      processing,
    });

    const message = (entry: unknown) =>
      JSON.stringify({ type: "asset", asset: entry });

    // Let answered requests' continuations run, without letting React
    // render.
    const flush = () =>
      new Promise<void>((resolve) => {
        setTimeout(resolve, 0);
      });

    // A body that reads at once, so a sign-in lands within one act.
    const samAtOnce = () =>
      ({
        status: 200,
        json: () => Promise.resolve({ username: "sam", role: "admin" }),
      }) as Response;

    const socket = (index: number) => {
      const found = sockets.at(index);
      if (!found) throw new Error(`socket ${String(index)} was not opened`);
      return found;
    };

    // Answer every list request not yet answered with `assets`.
    async function answerLists(
      server: ReturnType<typeof raceServer>,
      ...assets: unknown[]
    ) {
      await act(async () => {
        for (const request of server.lists) {
          request.answer(Response.json({ assets }));
        }
        await flush();
      });
    }

    // Two presses of Sign in before either answers; the first answer shows
    // the Library, whose list request waits.
    async function signedInTwice(server: ReturnType<typeof raceServer>) {
      render(<Access />);
      await submit("Sign in");
      fireEvent.click(screen.getByRole("button", { name: "Sign in" }));
      await waitFor(() => {
        server.signIn(1);
      });
      await act(async () => {
        server.signIn(0).answer(samAtOnce());
        await flush();
      });
      await screen.findByText("Loading the library…");
      expect(sockets).toHaveLength(1);
    }

    // The sign-out answers, then the second sign-in, before React renders.
    // `then` runs in the same act, once both have landed.
    async function signOutAndInAgain(
      server: ReturnType<typeof raceServer>,
      then: () => void,
    ) {
      fireEvent.click(screen.getByRole("button", { name: "Sign out" }));
      await waitFor(() => {
        server.signOut();
      });
      await act(async () => {
        server.signOut().answer(new Response(null, { status: 204 }));
        server.signIn(1).answer(samAtOnce());
        await flush();
        then();
        await flush();
      });
    }

    // The new view is signed in, and a message on its socket reaches its
    // Library.
    async function newViewStays(server: ReturnType<typeof raceServer>) {
      screen.getByRole("button", { name: "Sign out" });
      expect(sockets).toHaveLength(2);
      act(() => {
        socket(1).open();
      });
      await answerLists(server);
      act(() => {
        socket(1).receive(message(asset("a2", "m31.jpg")));
      });
      await screen.findByRole("img", { name: "m31.jpg" });
      screen.getByRole("button", { name: "Sign out" });
    }

    it("adds a card from a message after the opening's list load", async () => {
      const server = raceServer();
      render(<Access />);
      await submit("Sign in");
      await act(async () => {
        server.signIn(0).answer(samAtOnce());
        await flush();
      });
      await screen.findByText("Loading the library…");
      act(() => {
        socket(0).open();
      });
      expect(server.lists).toHaveLength(2);
      await answerLists(server, asset("a1", "nebula.png"));
      act(() => {
        socket(0).receive(message(asset("a2", "m31.jpg")));
      });
      await screen.findByRole("img", { name: "m31.jpg" });
      screen.getByRole("img", { name: "nebula.png" });
    });

    // image-upload "While the socket is down".
    it("keeps the list, with no message, while the socket is down", async () => {
      const server = raceServer();
      render(<Access />);
      await submit("Sign in");
      await act(async () => {
        server.signIn(0).answer(samAtOnce());
        await flush();
      });
      await answerLists(server, asset("a1", "nebula.png"));
      const before = screen.getByRole("region", {
        name: "Library",
      }).textContent;
      act(() => {
        socket(0).serverClose(1006);
      });
      screen.getByRole("img", { name: "nebula.png" });
      expect(screen.getByRole("region", { name: "Library" }).textContent).toBe(
        before,
      );
    });

    it("keeps the new session when the old socket closes with 1008 before React renders", async () => {
      const server = raceServer();
      await signedInTwice(server);
      await signOutAndInAgain(server, () => {
        socket(0).serverClose(1008);
      });
      await newViewStays(server);
    });

    it("keeps the new session when the old socket closes with 1008 after React renders", async () => {
      const server = raceServer();
      await signedInTwice(server);
      await signOutAndInAgain(server, () => undefined);
      act(() => {
        socket(0).serverClose(1008);
      });
      await newViewStays(server);
    });

    it("keeps the new session when the old Library's list answers 401 before React renders", async () => {
      const server = raceServer();
      await signedInTwice(server);
      await signOutAndInAgain(server, () => {
        server
          .list(0)
          .answer(Response.json({ error: "unauthenticated" }, { status: 401 }));
      });
      await newViewStays(server);
    });

    describe("at an asset page address", () => {
      const id = "0b6f3c2e-8d1a-4f7b-9c3e-2a5d6e7f8091";

      beforeEach(() => {
        history.replaceState(null, "", `/assets/${id}`);
      });

      afterEach(() => {
        history.replaceState(null, "", "/");
      });

      // image-upload "The asset page does not change".
      it("leaves the asset page as it is when a message arrives", async () => {
        const nebula = {
          ...asset(id, "nebula.png"),
          processing_messages: [],
          media_type: "image/png",
          facets: [],
        };
        stubServer({
          "GET /api/claim": [200, { open: false }],
          "GET /api/session": [200, { username: "sam", role: "admin" }],
          [`GET /api/assets/${id}`]: [200, { asset: nebula }],
        });
        render(<Access />);
        await screen.findByText("Pending");
        act(() => {
          socket(0).open();
          socket(0).receive(message(asset(id, "nebula.png", "satisfied")));
        });
        screen.getByText("Pending");
        expect(screen.queryByText("Done")).toBeNull();
      });
    });
  });
});

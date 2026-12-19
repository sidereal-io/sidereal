import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import Library from "./Library.tsx";
import { createLibraryFeed, type LibraryFeed } from "./libraryFeed.ts";
import SignedIn from "./SignedIn.tsx";

type Answer = [status: number, body?: unknown];

// A turn in a list of answers that gets no answer, like a network error.
const noAnswer = Symbol("no answer");

// One answer, or a list of turns given in turn (the last one repeats).
// A request with no answer fails like a network error.
type Answers = Partial<Record<string, Answer | (Answer | typeof noAnswer)[]>>;

function stubServer(answers: Answers) {
  const asked = new Map<string, number>();
  const fetch = vi.fn((input: string, init?: RequestInit) => {
    const key = `${init?.method ?? "GET"} ${input}`;
    const entry = answers[key];
    if (!entry) return Promise.reject(new TypeError("network error"));
    const turn = asked.get(key) ?? 0;
    asked.set(key, turn + 1);
    const list = (typeof entry[0] === "number" ? [entry] : entry) as readonly (
      Answer | typeof noAnswer
    )[];
    const answer = list[Math.min(turn, list.length - 1)];
    if (answer === noAnswer) {
      return Promise.reject(new TypeError("network error"));
    }
    const [status, body] = answer;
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

const entry = (id: string, name: string) => ({
  id,
  kind: "image",
  name,
  current_version_id: `${id}-v`,
  media_type: "image/png",
  original_url: `/api/assets/${id}/original`,
  preview_url: null,
  processing: "pending",
});

const nebula = entry("a1", "nebula.png");
const andromeda = entry("a2", "m31.jpg");

const listAnswer = (...assets: unknown[]): Answer => [200, { assets }];

const button = (name: string) => screen.queryByRole("button", { name });

// The lines under an image, in order: its name, then its processing state.
const caption = (name: string) =>
  Array.from(
    screen.getByRole("link", { name }).querySelector("figcaption")?.children ??
      [],
    (line) => line.textContent,
  );

// The body of the image pack's 415.
const refusedFormat = {
  error: "unsupported format: only PNG, JPEG and TIFF images are supported",
  reason: "only PNG, JPEG and TIFF images are supported",
};

// A session signal that Access never aborts.
const live = () => new AbortController().signal;

// The Library as the signed-in view shows it, with the upload above it.
function showLibrary(onSessionLost = vi.fn(), session = live()) {
  render(<SignedIn onSessionLost={onSessionLost} session={session} />);
  return onSessionLost;
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("Library", () => {
  it("says it is loading before the list answers", async () => {
    const fetch = vi.fn(() => new Promise<Response>(() => undefined));
    vi.stubGlobal("fetch", fetch);
    showLibrary();
    await screen.findByText("Loading the library…");
    expect(fetch).toHaveBeenCalledWith("/api/assets", expect.anything());
  });

  it("shows the empty-library message for an empty list", async () => {
    stubServer({ "GET /api/assets": listAnswer() });
    showLibrary();
    await screen.findByText("No images yet. Upload an image to start.");
    expect(screen.queryByText("Loading the library…")).toBeNull();
    expect(button("Retry")).toBeNull();
  });

  it("shows each image with its name, from its original URL", async () => {
    stubServer({ "GET /api/assets": listAnswer(nebula, andromeda) });
    showLibrary();
    const image = await screen.findByRole("img", { name: "nebula.png" });
    expect(image.getAttribute("src")).toBe("/api/assets/a1/original");
    screen.getByText("nebula.png");
    screen.getByText("m31.jpg");
    expect(
      screen.getByRole("img", { name: "m31.jpg" }).getAttribute("src"),
    ).toBe("/api/assets/a2/original");
    expect(
      screen.queryByText("No images yet. Upload an image to start."),
    ).toBeNull();
  });

  it("makes each image and its name one link to its asset page", async () => {
    stubServer({ "GET /api/assets": listAnswer(nebula, andromeda) });
    showLibrary();
    await screen.findByRole("img", { name: "nebula.png" });
    const links = screen.getAllByRole("link");
    expect(links.map((link) => link.getAttribute("href"))).toEqual([
      "/assets/a1",
      "/assets/a2",
    ]);
    const link = screen.getByRole("link", { name: "nebula.png" });
    expect(link.contains(screen.getByRole("img", { name: "nebula.png" }))).toBe(
      true,
    );
    expect(link.contains(screen.getByText("nebula.png"))).toBe(true);
  });

  it("shows each image's processing state as a word under its name", async () => {
    stubServer({
      "GET /api/assets": listAnswer(
        { ...entry("a1", "pending.png"), processing: "pending" },
        { ...entry("a2", "running.png"), processing: "running" },
        { ...entry("a3", "blocked.png"), processing: "blocked" },
        { ...entry("a4", "satisfied.png"), processing: "satisfied" },
        { ...entry("a5", "attention.png"), processing: "needs_attention" },
      ),
    });
    showLibrary();
    await screen.findByRole("img", { name: "pending.png" });
    expect(caption("pending.png")).toEqual(["pending.png", "Pending"]);
    expect(caption("running.png")).toEqual(["running.png", "Running"]);
    expect(caption("blocked.png")).toEqual(["blocked.png", "Blocked"]);
    expect(caption("satisfied.png")).toEqual(["satisfied.png", "Done"]);
    expect(caption("attention.png")).toEqual([
      "attention.png",
      "Needs attention",
    ]);
  });

  it("keeps the state of the list's last load until the list loads again", async () => {
    const fetch = stubServer({
      "GET /api/assets": [
        listAnswer(nebula),
        listAnswer({ ...nebula, processing: "satisfied" }),
      ],
    });
    const props = {
      onSessionLost: vi.fn(),
      lines: [],
      busy: false,
      onUpload: vi.fn(),
    };
    const { rerender } = render(<Library {...props} saved={0} />);
    await screen.findByRole("img", { name: "nebula.png" });
    expect(caption("nebula.png")).toEqual(["nebula.png", "Pending"]);
    rerender(<Library {...props} saved={0} />);
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(caption("nebula.png")).toEqual(["nebula.png", "Pending"]);
    rerender(<Library {...props} saved={1} />);
    await waitFor(() => {
      expect(caption("nebula.png")).toEqual(["nebula.png", "Done"]);
    });
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it("shows a name holding markup as literal text", async () => {
    stubServer({
      "GET /api/assets": listAnswer(entry("a3", "<b>bold</b>.png")),
    });
    const { container } = render(
      <SignedIn onSessionLost={vi.fn()} session={live()} />,
    );
    await screen.findByText("<b>bold</b>.png");
    expect(container.querySelector("b")).toBeNull();
  });

  it("keeps a 3:2 frame until the image loads, then takes its own shape", async () => {
    stubServer({ "GET /api/assets": listAnswer(nebula) });
    showLibrary();
    const image = await screen.findByRole("img", { name: "nebula.png" });
    // The link is the grid's item, so it carries the image's shape.
    const figure = image.closest("a");
    expect(figure?.style.getPropertyValue("--library-ratio")).toBe("");
    Object.defineProperty(image, "naturalWidth", { value: 2000 });
    Object.defineProperty(image, "naturalHeight", { value: 1000 });
    fireEvent.load(image);
    expect(figure?.style.getPropertyValue("--library-ratio")).toBe("2");
  });

  it.each([
    ["a 503", { "GET /api/assets": [503, { error: "unavailable" }] }],
    ["a network error", {}],
    ["a body with no list", { "GET /api/assets": [200, { other: [] }] }],
    [
      "an entry with no name",
      { "GET /api/assets": listAnswer({ ...nebula, name: 3 }) },
    ],
    [
      "an entry with no current version",
      {
        "GET /api/assets": listAnswer({
          ...nebula,
          current_version_id: undefined,
        }),
      },
    ],
    [
      "an original URL that names another Asset",
      {
        "GET /api/assets": listAnswer({
          ...nebula,
          original_url: "/api/assets/a2/original",
        }),
      },
    ],
    [
      "an original URL off the API",
      {
        "GET /api/assets": listAnswer({
          ...nebula,
          original_url: "https://elsewhere.invalid/x.png",
        }),
      },
    ],
    [
      "a preview URL off the API",
      {
        "GET /api/assets": listAnswer({
          ...nebula,
          preview_url: "https://example.com/x.jpg",
        }),
      },
    ],
    [
      "a preview URL that names another Asset",
      {
        "GET /api/assets": listAnswer({
          ...nebula,
          preview_url: "/api/assets/a2/preview",
        }),
      },
    ],
    [
      "a preview URL that is not text",
      { "GET /api/assets": listAnswer({ ...nebula, preview_url: 1 }) },
    ],
    [
      "an entry with no preview URL",
      {
        "GET /api/assets": listAnswer({ ...nebula, preview_url: undefined }),
      },
    ],
    [
      "a processing state the Library does not know",
      {
        "GET /api/assets": listAnswer({ ...nebula, processing: "finished" }),
      },
    ],
    [
      "a processing state that names an object property",
      {
        "GET /api/assets": listAnswer({ ...nebula, processing: "toString" }),
      },
    ],
    [
      "a processing state that is not text",
      { "GET /api/assets": listAnswer({ ...nebula, processing: 1 }) },
    ],
    [
      "an entry with no processing state",
      {
        "GET /api/assets": listAnswer({ ...nebula, processing: undefined }),
      },
    ],
  ] satisfies [string, Answers][])(
    "shows a list error with Retry, not the empty message, on %s",
    async (_, answers) => {
      stubServer(answers);
      showLibrary();
      await screen.findByText("The library could not be loaded.");
      screen.getByRole("button", { name: "Retry" });
      expect(
        screen.queryByText("No images yet. Upload an image to start."),
      ).toBeNull();
      expect(screen.queryByRole("img")).toBeNull();
      expect(document.body.textContent).not.toContain("unavailable");
    },
  );

  it("loads the list again on Retry", async () => {
    const fetch = stubServer({
      "GET /api/assets": [[503, { error: "unavailable" }], listAnswer(nebula)],
    });
    showLibrary();
    fireEvent.click(await screen.findByRole("button", { name: "Retry" }));
    await screen.findByRole("img", { name: "nebula.png" });
    expect(screen.queryByText("The library could not be loaded.")).toBeNull();
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it("shows an image from its preview when it has one", async () => {
    stubServer({
      "GET /api/assets": listAnswer(
        { ...entry("a3", "m42.tif"), preview_url: "/api/assets/a3/preview" },
        nebula,
      ),
    });
    showLibrary();
    const image = await screen.findByRole("img", { name: "m42.tif" });
    expect(image.getAttribute("src")).toBe("/api/assets/a3/preview");
    screen.getByText("m42.tif");
    expect(
      screen.getByRole("img", { name: "nebula.png" }).getAttribute("src"),
    ).toBe("/api/assets/a1/original");
  });

  it("shows a preview that a later list gives after the original failed to show", async () => {
    const tiff = entry("a3", "m42.tif");
    stubServer({
      "GET /api/assets": [
        listAnswer(tiff),
        listAnswer({ ...tiff, preview_url: "/api/assets/a3/preview" }),
      ],
    });
    const props = {
      onSessionLost: vi.fn(),
      lines: [],
      busy: false,
      onUpload: vi.fn(),
    };
    const { rerender } = render(<Library {...props} saved={0} />);
    fireEvent.error(await screen.findByRole("img", { name: "m42.tif" }));
    screen.getByText("This image could not be displayed.");
    rerender(<Library {...props} saved={1} />);
    const image = await screen.findByRole("img", { name: "m42.tif" });
    expect(image.getAttribute("src")).toBe("/api/assets/a3/preview");
    expect(screen.queryByText("This image could not be displayed.")).toBeNull();
  });

  it("keeps the name and says so when an image cannot display", async () => {
    stubServer({ "GET /api/assets": listAnswer(nebula, andromeda) });
    showLibrary();
    const image = await screen.findByRole("img", { name: "nebula.png" });
    fireEvent.error(image);
    screen.getByText("This image could not be displayed.");
    screen.getByText("nebula.png");
    expect(screen.queryByRole("img", { name: "nebula.png" })).toBeNull();
    screen.getByRole("img", { name: "m31.jpg" });
  });

  // image-upload "A frame with no preview".
  it("shows No preview yet. for a frame with no preview, and loads nothing", async () => {
    const fetch = stubServer({
      "GET /api/assets": listAnswer({
        ...entry("a4", "m42.fits"),
        media_type: "image/fits",
        processing: "satisfied",
      }),
    });
    showLibrary();
    await screen.findByText("No preview yet.");
    expect(caption("m42.fits")).toEqual(["m42.fits", "Done"]);
    expect(
      screen.getByRole("link", { name: "m42.fits" }).getAttribute("href"),
    ).toBe("/assets/a4");
    expect(screen.queryByRole("img")).toBeNull();
    expect(document.querySelector("[src]")).toBeNull();
    expect(fetch).not.toHaveBeenCalledWith(
      "/api/assets/a4/original",
      expect.anything(),
    );
  });

  // image-upload "A TIFF with no preview still loads its original".
  it("loads the original of a TIFF with no preview", async () => {
    stubServer({
      "GET /api/assets": listAnswer({
        ...entry("a3", "m42.tif"),
        media_type: "image/tiff",
      }),
    });
    showLibrary();
    const image = await screen.findByRole("img", { name: "m42.tif" });
    expect(image.getAttribute("src")).toBe("/api/assets/a3/original");
    expect(screen.queryByText("No preview yet.")).toBeNull();
  });

  // image-upload "A list entry with no media type".
  it.each([
    ["no", undefined],
    ["an empty", ""],
    ["a numeric", 7],
  ])(
    "shows its library error for an entry with %s media type",
    async (_, mediaType) => {
      stubServer({
        "GET /api/assets": listAnswer({ ...nebula, media_type: mediaType }),
      });
      showLibrary();
      await screen.findByText("The library could not be loaded.");
      screen.getByRole("button", { name: "Retry" });
      expect(screen.queryByText("nebula.png")).toBeNull();
    },
  );

  it("reports a lost session when the list answers 401", async () => {
    stubServer({ "GET /api/assets": [401, { error: "unauthenticated" }] });
    const onSessionLost = showLibrary();
    await waitFor(() => {
      expect(onSessionLost).toHaveBeenCalledTimes(1);
    });
    expect(screen.queryByText("The library could not be loaded.")).toBeNull();
  });

  it("ignores a list that answers after the library is gone", async () => {
    const late = deferred();
    vi.stubGlobal(
      "fetch",
      vi.fn(() => late.promise),
    );
    const onSessionLost = vi.fn();
    const { unmount } = render(
      <SignedIn onSessionLost={onSessionLost} session={live()} />,
    );
    await screen.findByText("Loading the library…");
    unmount();
    // Even an answer that would end the session is ignored.
    await act(async () => {
      late.answer(Response.json({ error: "unauthenticated" }, { status: 401 }));
      await late.promise;
    });
    expect(onSessionLost).not.toHaveBeenCalled();
  });

  it("loads the list again when the saved count goes up", async () => {
    const fetch = stubServer({
      "GET /api/assets": [listAnswer(), listAnswer(nebula)],
    });
    const props = {
      onSessionLost: vi.fn(),
      lines: [],
      busy: false,
      onUpload: vi.fn(),
    };
    const { rerender } = render(<Library {...props} saved={0} />);
    await screen.findByText("No images yet. Upload an image to start.");
    rerender(<Library {...props} saved={0} />);
    expect(fetch).toHaveBeenCalledTimes(1);
    rerender(<Library {...props} saved={1} />);
    await screen.findByRole("img", { name: "nebula.png" });
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it("hands the chosen files to onUpload and shows the lines it is given", async () => {
    stubServer({ "GET /api/assets": listAnswer() });
    const onUpload = vi.fn();
    render(
      <Library
        onSessionLost={vi.fn()}
        lines={[{ name: "m31.png", kind: "sending" }]}
        busy
        onUpload={onUpload}
        saved={0}
      />,
    );
    await screen.findByText("Uploading m31.png…");
    expect(button("Upload")?.hasAttribute("disabled")).toBe(true);
    const file = new File(["x"], "m42.png", { type: "image/png" });
    const input =
      document.querySelector<HTMLInputElement>('input[type="file"]');
    if (!input) throw new Error("no file input");
    fireEvent.change(input, { target: { files: [file] } });
    expect(onUpload).toHaveBeenCalledWith([file]);
  });

  describe("upload", () => {
    const png = () =>
      new File([new Uint8Array([0x89, 0x50, 0x4e, 0x47])], "nebula.png", {
        type: "image/png",
      });

    const named = (name: string) =>
      new File([new Uint8Array([0x89, 0x50, 0x4e, 0x47])], name, {
        type: "image/png",
      });

    // The file input the Upload button opens.
    const picker = () => {
      const input =
        document.querySelector<HTMLInputElement>('input[type="file"]');
      if (!input) throw new Error("no file input");
      return input;
    };

    function choose(...files: File[]) {
      fireEvent.change(picker(), { target: { files } });
    }

    // The text of each line in the list of uploads, in order.
    const lines = () =>
      Array.from(
        screen.getByRole("list", { name: "Uploads" }).querySelectorAll("li"),
        (item) => item.textContent,
      );

    const listRequests = (fetch: ReturnType<typeof vi.fn>) =>
      fetch.mock.calls.filter(
        ([url, init]) =>
          url === "/api/assets" && !(init as RequestInit | undefined)?.method,
      );

    // A server whose list is empty and whose uploads each answer only when
    // the test releases them, in the order they are sent.
    function heldUploads(count: number) {
      const held = Array.from({ length: count }, deferred);
      let sent = 0;
      const fetch = vi.fn((_input: string, init?: RequestInit) => {
        if (init?.method !== "POST") {
          return Promise.resolve(Response.json({ assets: [] }));
        }
        const next = held.at(sent++);
        return next ? next.promise : Promise.reject(new TypeError("extra"));
      });
      vi.stubGlobal("fetch", fetch);
      const release = async (index: number, response: Response) => {
        await act(async () => {
          held[index]?.answer(response);
          await held[index]?.promise;
        });
      };
      return { fetch, release };
    }

    const uploads = (fetch: ReturnType<typeof vi.fn>) =>
      fetch.mock.calls.filter(
        ([url, init]) =>
          url === "/api/assets" &&
          (init as RequestInit | undefined)?.method === "POST",
      );

    it("opens the file picker from one Upload button, for any file", async () => {
      stubServer({ "GET /api/assets": listAnswer() });
      showLibrary();
      const upload = await screen.findByRole("button", { name: "Upload" });
      const click = vi.spyOn(picker(), "click");
      fireEvent.click(upload);
      expect(click).toHaveBeenCalledTimes(1);
      expect(picker().hasAttribute("accept")).toBe(false);
      expect(picker().multiple).toBe(true);
    });

    it("sends the chosen file at once, as the multipart field file", async () => {
      const fetch = stubServer({
        "GET /api/assets": listAnswer(),
        "POST /api/assets": [201, { asset: nebula }],
      });
      showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      const file = png();
      choose(file);
      await waitFor(() => {
        expect(uploads(fetch)).toHaveLength(1);
      });
      const body = (uploads(fetch)[0]?.[1] as RequestInit).body;
      expect(body).toBeInstanceOf(FormData);
      expect((body as FormData).get("file")).toBe(file);
      expect([...(body as FormData).keys()]).toEqual(["file"]);
    });

    it("sends the files of one pick in turn, one request at a time", async () => {
      const { fetch, release } = heldUploads(3);
      showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      const files = [named("a.png"), named("b.png"), named("c.png")];
      choose(...files);
      for (const [index, file] of files.entries()) {
        await waitFor(() => {
          expect(uploads(fetch)).toHaveLength(index + 1);
        });
        const body = (uploads(fetch)[index]?.[1] as RequestInit)
          .body as FormData;
        expect(body.get("file")).toBe(file);
        expect([...body.keys()]).toEqual(["file"]);
        // The next file waits until this one has its answer.
        await act(async () => {
          await Promise.resolve();
        });
        expect(uploads(fetch)).toHaveLength(index + 1);
        await release(index, Response.json({ asset: nebula }, { status: 201 }));
      }
      await waitFor(() => {
        expect(
          screen
            .getByRole("button", { name: "Upload" })
            .hasAttribute("disabled"),
        ).toBe(false);
      });
      expect(uploads(fetch)).toHaveLength(3);
    });

    it("shows one line for each file of a pick, in pick order", async () => {
      const second = deferred();
      let sent = 0;
      vi.stubGlobal(
        "fetch",
        vi.fn((_input: string, init?: RequestInit) => {
          if (init?.method !== "POST") {
            return Promise.resolve(Response.json({ assets: [] }));
          }
          sent += 1;
          return sent === 1
            ? Promise.resolve(Response.json({ asset: nebula }, { status: 201 }))
            : second.promise;
        }),
      );
      showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      choose(named("a.png"), named("b.png"), named("c.png"));
      await screen.findByText("Uploading b.png…");
      expect(lines()).toEqual([
        "a.png was uploaded.",
        "Uploading b.png…",
        "c.png is waiting.",
      ]);
      const items = screen
        .getByRole("list", { name: "Uploads" })
        .querySelectorAll("li");
      for (const item of items) {
        expect(item.className).toBe("library-status");
      }
    });

    it("shows a waiting filename holding markup as literal text", async () => {
      vi.stubGlobal(
        "fetch",
        vi.fn((_input: string, init?: RequestInit) =>
          init?.method === "POST"
            ? new Promise<Response>(() => undefined)
            : Promise.resolve(Response.json({ assets: [] })),
        ),
      );
      const { container } = render(
        <SignedIn onSessionLost={vi.fn()} session={live()} />,
      );
      await screen.findByRole("button", { name: "Upload" });
      choose(
        named("a.png"),
        new File(["x"], "<b>m42</b>.png", { type: "image/png" }),
      );
      await screen.findByText("<b>m42</b>.png is waiting.");
      expect(container.querySelector("b")).toBeNull();
    });

    it("replaces the last pick's lines with the next pick's", async () => {
      stubServer({
        "GET /api/assets": listAnswer(),
        "POST /api/assets": [409],
      });
      showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      choose(named("a.png"), named("b.png"));
      await screen.findByText("b.png is already in the library.");
      choose(named("c.png"));
      await screen.findByText("c.png is already in the library.");
      expect(lines()).toEqual(["c.png is already in the library."]);
    });

    it("keeps the last lines when the picker is cancelled", async () => {
      const fetch = stubServer({
        "GET /api/assets": listAnswer(),
        "POST /api/assets": [409],
      });
      showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      choose(named("a.png"));
      await screen.findByText("a.png is already in the library.");
      choose();
      expect(lines()).toEqual(["a.png is already in the library."]);
      expect(uploads(fetch)).toHaveLength(1);
    });

    it("sends every file of a pick, whatever the answers before it", async () => {
      const fetch = stubServer({
        "GET /api/assets": listAnswer(),
        "POST /api/assets": [
          [415, refusedFormat],
          [409],
          noAnswer,
          [201, { asset: nebula }],
        ],
      });
      showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      const files = ["a.png", "b.png", "c.png", "d.png"].map(named);
      choose(...files);
      await screen.findByText("d.png was uploaded.");
      expect(
        uploads(fetch).map(([, init]) =>
          ((init as RequestInit).body as FormData).get("file"),
        ),
      ).toEqual(files);
      expect(lines()).toEqual([
        "a.png was not uploaded: only PNG, JPEG and TIFF images are supported.",
        "b.png is already in the library.",
        "No answer came back for c.png. It is safe to upload it again: if it was saved, Sidereal will find it.",
        "d.png was uploaded.",
      ]);
    });

    it("gives each refused file of a pick its own reason", async () => {
      stubServer({
        "GET /api/assets": listAnswer(),
        "POST /api/assets": [[413], [415, refusedFormat], [400], [503]],
      });
      showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      choose(...["a.png", "b.png", "c.png", "d.png"].map(named));
      await screen.findByText(/^d\.png was not uploaded/);
      expect(lines()).toEqual([
        "a.png was not uploaded: it is larger than the 100 MiB limit.",
        "b.png was not uploaded: only PNG, JPEG and TIFF images are supported.",
        "c.png was not uploaded: choose one image file and try again.",
        "d.png was not uploaded: the server could not save it. Try again later.",
      ]);
    });

    it("loads the list again after each saved file, not after a 409", async () => {
      const { fetch, release } = heldUploads(3);
      showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      choose(named("a.png"), named("b.png"), named("c.png"));
      await waitFor(() => {
        expect(uploads(fetch)).toHaveLength(1);
      });
      const before = listRequests(fetch).length;
      await release(0, Response.json({ asset: nebula }, { status: 201 }));
      await waitFor(() => {
        expect(listRequests(fetch)).toHaveLength(before + 1);
      });
      await waitFor(() => {
        expect(uploads(fetch)).toHaveLength(2);
      });
      await release(1, new Response(null, { status: 409 }));
      await screen.findByText("b.png is already in the library.");
      await waitFor(() => {
        expect(uploads(fetch)).toHaveLength(3);
      });
      expect(listRequests(fetch)).toHaveLength(before + 1);
      await release(2, Response.json({ asset: nebula }, { status: 201 }));
      await waitFor(() => {
        expect(listRequests(fetch)).toHaveLength(before + 2);
      });
    });

    it("loads the list again after a lost answer, before the next file answers", async () => {
      let sent = 0;
      const held = deferred();
      const fetch = vi.fn((_input: string, init?: RequestInit) => {
        if (init?.method !== "POST") {
          return Promise.resolve(Response.json({ assets: [] }));
        }
        sent += 1;
        return sent === 1
          ? Promise.reject(new TypeError("network error"))
          : held.promise;
      });
      vi.stubGlobal("fetch", fetch);
      showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      const before = listRequests(fetch).length;
      choose(named("a.png"), named("b.png"));
      await screen.findByText("Uploading b.png…");
      await waitFor(() => {
        expect(listRequests(fetch)).toHaveLength(before + 1);
      });
      screen.getByText("Uploading b.png…");
    });

    it("shows every saved file of a pick by name", async () => {
      const saved: unknown[] = [];
      const known = new Map([
        ["nebula.png", nebula],
        ["m31.jpg", andromeda],
      ]);
      vi.stubGlobal(
        "fetch",
        vi.fn((_input: string, init?: RequestInit) => {
          if (init?.method !== "POST") {
            return Promise.resolve(Response.json({ assets: [...saved] }));
          }
          const file = (init.body as FormData).get("file") as File;
          const asset = known.get(file.name);
          saved.push(asset);
          return Promise.resolve(Response.json({ asset }, { status: 201 }));
        }),
      );
      showLibrary();
      await screen.findByText("No images yet. Upload an image to start.");
      choose(named("nebula.png"), named("m31.jpg"));
      await screen.findByRole("img", { name: "nebula.png" });
      await screen.findByRole("img", { name: "m31.jpg" });
    });

    it("shows the filename while pending and sends no second request", async () => {
      const { fetch } = heldUploads(2);
      showLibrary();
      const upload = await screen.findByRole("button", { name: "Upload" });
      choose(named("a.png"), named("b.png"));
      await screen.findByText("Uploading a.png…");
      expect(upload.hasAttribute("disabled")).toBe(true);
      fireEvent.click(upload);
      choose(named("c.png"));
      expect(uploads(fetch)).toHaveLength(1);
      expect(lines()).toEqual(["Uploading a.png…", "b.png is waiting."]);
    });

    it("enables Upload only once every file of the pick has its answer", async () => {
      const { fetch, release } = heldUploads(2);
      showLibrary();
      const upload = await screen.findByRole("button", { name: "Upload" });
      choose(named("a.png"), named("b.png"));
      await screen.findByText("Uploading a.png…");
      await release(0, Response.json({ asset: nebula }, { status: 201 }));
      await screen.findByText("a.png was uploaded.");
      expect(upload.hasAttribute("disabled")).toBe(true);
      expect(uploads(fetch)).toHaveLength(2);
      await release(1, new Response(null, { status: 415 }));
      await screen.findByText(
        "b.png was not uploaded: its format is not supported.",
      );
      expect(upload.hasAttribute("disabled")).toBe(false);
    });

    it("shows the new image after success, without a page reload", async () => {
      const fetch = stubServer({
        "GET /api/assets": [listAnswer(), listAnswer(nebula)],
        "POST /api/assets": [201, { asset: nebula }],
      });
      showLibrary();
      await screen.findByText("No images yet. Upload an image to start.");
      choose(png());
      await screen.findByRole("img", { name: "nebula.png" });
      expect(lines()).toEqual(["nebula.png was uploaded."]);
      expect(caption("nebula.png")).toEqual(["nebula.png", "Pending"]);
      expect(
        fetch.mock.calls.filter(
          ([url, init]) => url === "/api/assets" && !init?.method,
        ),
      ).toHaveLength(2);
    });

    it.each([
      [
        413,
        "nebula.png was not uploaded: it is larger than the 100 MiB limit.",
      ],
      [415, "nebula.png was not uploaded: its format is not supported."],
      [
        400,
        "nebula.png was not uploaded: choose one image file and try again.",
      ],
      [
        503,
        "nebula.png was not uploaded: the server could not save it. Try again later.",
      ],
      [
        403,
        "nebula.png was not uploaded: the server could not save it. Try again later.",
      ],
    ])("shows a fixed message for a %i refusal", async (status, message) => {
      const fetch = stubServer({
        "GET /api/assets": listAnswer(),
        "POST /api/assets": [status, { error: "<b>server words</b>" }],
      });
      showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      choose(png());
      await screen.findByText(message);
      expect(document.body.textContent).not.toContain("server words");
      expect(screen.queryByText(/Uploading/)).toBeNull();
      // Nova can choose another file straight away.
      expect(
        screen.getByRole("button", { name: "Upload" }).hasAttribute("disabled"),
      ).toBe(false);
      expect(picker().value).toBe("");
      choose(png());
      await waitFor(() => {
        expect(uploads(fetch)).toHaveLength(2);
      });
    });

    it.each([
      ["no reason", { error: "unsupported format" }],
      ["a reason of 201 characters", { reason: "x".repeat(201) }],
      ["a reason that holds a line break", { reason: "only FITS\nfiles" }],
      ["an empty reason", { reason: "" }],
      ["a reason that is not text", { reason: 7 }],
    ])(
      "says the format is not supported for a 415 with %s",
      async (_, body) => {
        stubServer({
          "GET /api/assets": listAnswer(),
          "POST /api/assets": [415, body],
        });
        showLibrary();
        await screen.findByRole("button", { name: "Upload" });
        choose(named("a.gif"));
        await screen.findByText(
          "a.gif was not uploaded: its format is not supported.",
        );
      },
    );

    it.each([
      [
        "a full stop added",
        "only FITS files are supported",
        "only FITS files are supported.",
      ],
      [
        "its own full stop kept",
        "only FITS files are supported.",
        "only FITS files are supported.",
      ],
      ["200 characters kept", "y".repeat(200), `${"y".repeat(200)}.`],
    ])(
      "shows the server's reason for a 415, with %s",
      async (_, reason, shown) => {
        stubServer({
          "GET /api/assets": listAnswer(),
          "POST /api/assets": [
            415,
            { error: `unsupported format: ${reason}`, reason },
          ],
        });
        showLibrary();
        await screen.findByRole("button", { name: "Upload" });
        choose(named("a.fits"));
        await screen.findByText(`a.fits was not uploaded: ${shown}`);
      },
    );

    it("shows a 415 reason that holds markup as literal text", async () => {
      stubServer({
        "GET /api/assets": listAnswer(),
        "POST /api/assets": [415, { reason: "<b>bold</b> formats only" }],
      });
      showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      choose(named("a.gif"));
      await screen.findByText(
        "a.gif was not uploaded: <b>bold</b> formats only.",
      );
      expect(document.querySelector("b")).toBeNull();
    });

    it.each([
      ["nebula.png", "nebula.png is already in the library."],
      [
        "m31-final.png",
        "m31-final.png is already in the library as nebula.png.",
      ],
    ])(
      "says %s is already in the library when the upload answers 409",
      async (chosen, notice) => {
        const fetch = stubServer({
          "GET /api/assets": listAnswer(nebula),
          "POST /api/assets": [409, { asset: nebula }],
        });
        showLibrary();
        await screen.findByRole("img", { name: "nebula.png" });
        choose(named(chosen));
        await screen.findByText(notice);
        expect(document.body.textContent).not.toContain("was not uploaded");
        expect(screen.queryByText(/Uploading/)).toBeNull();
        expect(listRequests(fetch)).toHaveLength(1);
        expect(screen.getAllByRole("img")).toHaveLength(1);
        // Nova can choose another file straight away.
        expect(
          screen
            .getByRole("button", { name: "Upload" })
            .hasAttribute("disabled"),
        ).toBe(false);
        expect(picker().value).toBe("");
        choose(png());
        await waitFor(() => {
          expect(uploads(fetch)).toHaveLength(2);
        });
      },
    );

    it.each([
      ["no body", undefined],
      ["a body with no asset", { other: nebula }],
      ["an entry with no name", { asset: { ...nebula, name: 3 } }],
      ["an entry with an empty name", { asset: { ...nebula, name: "" } }],
      [
        "an entry with no current version",
        { asset: { ...nebula, current_version_id: undefined } },
      ],
      [
        "an original URL that names another Asset",
        { asset: { ...nebula, original_url: "/api/assets/a2/original" } },
      ],
      ["a list instead of an entry", { asset: [nebula] }],
      [
        "a processing state it does not know",
        { asset: { ...nebula, processing: "finished" } },
      ],
    ])(
      "gives the short notice, with no name from the body, for a 409 with %s",
      async (_, body) => {
        stubServer({
          "GET /api/assets": listAnswer(),
          "POST /api/assets": [409, body],
        });
        showLibrary();
        await screen.findByRole("button", { name: "Upload" });
        choose(named("m31-final.png"));
        await screen.findByText("m31-final.png is already in the library.");
        expect(document.body.textContent).not.toContain("nebula.png");
        expect(document.body.textContent).not.toContain("was not uploaded");
      },
    );

    it("shows an existing name holding markup as literal text", async () => {
      stubServer({
        "GET /api/assets": listAnswer(),
        "POST /api/assets": [409, { asset: entry("a3", "<b>bold</b>.png") }],
      });
      const { container } = render(
        <SignedIn onSessionLost={vi.fn()} session={live()} />,
      );
      await screen.findByRole("button", { name: "Upload" });
      choose(named("m31-final.png"));
      await screen.findByText(
        "m31-final.png is already in the library as <b>bold</b>.png.",
      );
      expect(container.querySelector("b")).toBeNull();
    });

    it("says the outcome is unknown, and loads the list again, when no answer comes back", async () => {
      // The server saved the file, but its answer was lost on the way.
      const fetch = stubServer({
        "GET /api/assets": [listAnswer(), listAnswer(nebula)],
      });
      showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      choose(png());
      await screen.findByText(
        "No answer came back for nebula.png. It is safe to upload it again: if it was saved, Sidereal will find it.",
      );
      expect(document.body.textContent).not.toContain("was not uploaded");
      await screen.findByRole("img", { name: "nebula.png" });
      expect(
        fetch.mock.calls.filter(
          ([url, init]) => url === "/api/assets" && !init?.method,
        ),
      ).toHaveLength(2);
      // The screen never sends the file again by itself.
      expect(uploads(fetch)).toHaveLength(1);
    });

    it("shows a filename holding markup as literal text", async () => {
      const pending = deferred();
      vi.stubGlobal(
        "fetch",
        vi.fn((_input: string, init?: RequestInit) =>
          init?.method === "POST"
            ? pending.promise
            : Promise.resolve(Response.json({ assets: [] })),
        ),
      );
      const { container } = render(
        <SignedIn onSessionLost={vi.fn()} session={live()} />,
      );
      await screen.findByRole("button", { name: "Upload" });
      choose(new File(["x"], "<b>m42</b>.png", { type: "image/png" }));
      await screen.findByText("Uploading <b>m42</b>.png…");
      expect(container.querySelector("b")).toBeNull();
    });

    it("reports a lost session when the upload answers 401", async () => {
      stubServer({
        "GET /api/assets": listAnswer(),
        "POST /api/assets": [401, { error: "unauthenticated" }],
      });
      const onSessionLost = showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      choose(png());
      await waitFor(() => {
        expect(onSessionLost).toHaveBeenCalledTimes(1);
      });
    });

    it("sends no more files of the pick after an upload answers 401", async () => {
      const fetch = stubServer({
        "GET /api/assets": listAnswer(),
        "POST /api/assets": [401, { error: "unauthenticated" }],
      });
      const onSessionLost = showLibrary();
      await screen.findByRole("button", { name: "Upload" });
      choose(named("a.png"), named("b.png"), named("c.png"));
      await waitFor(() => {
        expect(onSessionLost).toHaveBeenCalledTimes(1);
      });
      await act(async () => {
        await Promise.resolve();
      });
      expect(uploads(fetch)).toHaveLength(1);
    });

    it("sends no more files once the session signal is aborted", async () => {
      const { fetch, release } = heldUploads(2);
      const session = new AbortController();
      const onSessionLost = showLibrary(vi.fn(), session.signal);
      await screen.findByRole("button", { name: "Upload" });
      choose(named("a.png"), named("b.png"));
      await screen.findByText("Uploading a.png…");
      const lists = listRequests(fetch).length;
      session.abort();
      await release(0, Response.json({ asset: nebula }, { status: 201 }));
      await act(async () => {
        await Promise.resolve();
      });
      expect(uploads(fetch)).toHaveLength(1);
      expect(lines()).toEqual(["Uploading a.png…", "b.png is waiting."]);
      expect(listRequests(fetch)).toHaveLength(lists);
      expect(onSessionLost).not.toHaveBeenCalled();
      screen.getByRole("region", { name: "Library" });
    });

    it("sends no more files once the Library is gone", async () => {
      const { fetch, release } = heldUploads(2);
      const onSessionLost = vi.fn();
      const { unmount } = render(
        <SignedIn onSessionLost={onSessionLost} session={live()} />,
      );
      await screen.findByRole("button", { name: "Upload" });
      choose(named("a.png"), named("b.png"));
      await screen.findByText("Uploading a.png…");
      const lists = listRequests(fetch).length;
      unmount();
      await release(0, Response.json({ asset: nebula }, { status: 201 }));
      await act(async () => {
        await Promise.resolve();
      });
      expect(uploads(fetch)).toHaveLength(1);
      expect(listRequests(fetch)).toHaveLength(lists);
      expect(onSessionLost).not.toHaveBeenCalled();
    });

    it("ignores an upload that answers after the library is gone", async () => {
      const pending = deferred();
      const fetch = vi.fn((_input: string, init?: RequestInit) =>
        init?.method === "POST"
          ? pending.promise
          : Promise.resolve(Response.json({ assets: [] })),
      );
      vi.stubGlobal("fetch", fetch);
      const onSessionLost = vi.fn();
      const { unmount } = render(
        <SignedIn onSessionLost={onSessionLost} session={live()} />,
      );
      await screen.findByRole("button", { name: "Upload" });
      choose(png());
      await screen.findByText("Uploading nebula.png…");
      unmount();
      await act(async () => {
        pending.answer(
          Response.json({ error: "unauthenticated" }, { status: 401 }),
        );
        await pending.promise;
      });
      expect(onSessionLost).not.toHaveBeenCalled();
      expect(fetch.mock.calls.filter(([, init]) => !init?.method)).toHaveLength(
        1,
      );
    });
  });
});

describe("Library with the events socket", () => {
  // One Asset's list entry, as the list and an Asset message hold it.
  function asset(
    id: string,
    name: string,
    {
      processing = "pending",
      preview = false,
      version = `${id}-v`,
    }: { processing?: string; preview?: boolean; version?: string } = {},
  ) {
    return {
      id,
      kind: "image",
      name,
      current_version_id: version,
      media_type: "image/png",
      original_url: `/api/assets/${id}/original`,
      preview_url: preview ? `/api/assets/${id}/preview` : null,
      processing,
    };
  }

  const message = (entry: unknown) =>
    JSON.stringify({ type: "asset", asset: entry });

  // Every list request, held until the test answers it.
  function heldLists() {
    const requests: ReturnType<typeof deferred>[] = [];
    const fetch = vi.fn(() => {
      const request = deferred();
      requests.push(request);
      return request.promise;
    });
    vi.stubGlobal("fetch", fetch);
    const request = (index: number) => {
      const held = requests.at(index);
      if (!held) throw new Error(`list request ${String(index)} was not sent`);
      return held;
    };
    return { requests, request };
  }

  const listOf = (...assets: unknown[]) => Response.json({ assets });

  // Let the answered request's continuations run, `response.json()`
  // included, without letting React render.
  const flush = () =>
    new Promise<void>((resolve) => {
      setTimeout(resolve, 0);
    });

  // The Library, fed by `feed`, as the signed-in view shows it. `reload`
  // stands for a saved upload, which loads the list again.
  function showFed(feed: LibraryFeed) {
    let saved = 0;
    const props = {
      onSessionLost: vi.fn(),
      lines: [],
      busy: false,
      onUpload: vi.fn(),
      feed,
    };
    const view = render(<Library {...props} saved={saved} />);
    return {
      reload() {
        saved += 1;
        view.rerender(<Library {...props} saved={saved} />);
      },
    };
  }

  // Answer the list request at `index` and let React show it.
  async function answer(
    server: ReturnType<typeof heldLists>,
    index: number,
    ...assets: unknown[]
  ) {
    await act(async () => {
      server.request(index).answer(listOf(...assets));
      await server.request(index).promise;
      await flush();
    });
  }

  function deliver(feed: LibraryFeed, ...data: string[]) {
    act(() => {
      for (const item of data) feed.message(item);
    });
  }

  const names = () =>
    screen
      .queryAllByRole("link")
      .map((link) => link.getAttribute("aria-label"));

  const imageOf = (name: string) =>
    screen.getByRole("img", { name }).getAttribute("src");

  it("adds the image of a new Asset at the end, with no list request", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    await answer(server, 0, asset("a1", "nebula.png"));
    deliver(feed, message(asset("a2", "m31.jpg")));
    expect(names()).toEqual(["nebula.png", "m31.jpg"]);
    expect(server.requests).toHaveLength(1);
  });

  it("changes an image's state from a message", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    await answer(server, 0, asset("a1", "nebula.png"));
    deliver(
      feed,
      message(asset("a1", "nebula.png", { processing: "satisfied" })),
    );
    expect(caption("nebula.png")).toEqual(["nebula.png", "Done"]);
    expect(server.requests).toHaveLength(1);
  });

  it("shows a preview that arrives, in the same place in the list", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    await answer(
      server,
      0,
      asset("a3", "m42.tif", { processing: "running" }),
      asset("a1", "nebula.png"),
    );
    deliver(
      feed,
      message(
        asset("a3", "m42.tif", { processing: "satisfied", preview: true }),
      ),
    );
    expect(names()).toEqual(["m42.tif", "nebula.png"]);
    expect(imageOf("m42.tif")).toBe("/api/assets/a3/preview");
    expect(caption("m42.tif")).toEqual(["m42.tif", "Done"]);
  });

  it("shows the list's own order after the next load", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    const library = showFed(feed);
    await answer(server, 0, asset("a1", "nebula.png"));
    deliver(
      feed,
      message(asset("a2", "m31.jpg")),
      message(asset("a3", "m42.tif")),
    );
    expect(names()).toEqual(["nebula.png", "m31.jpg", "m42.tif"]);
    library.reload();
    await answer(
      server,
      1,
      asset("a1", "nebula.png"),
      asset("a3", "m42.tif"),
      asset("a2", "m31.jpg"),
    );
    expect(names()).toEqual(["nebula.png", "m42.tif", "m31.jpg"]);
  });

  it("applies a message that arrives during a load over the list", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    deliver(
      feed,
      message(asset("a1", "nebula.png", { processing: "satisfied" })),
    );
    await answer(
      server,
      0,
      asset("a1", "nebula.png", { processing: "running" }),
    );
    expect(caption("nebula.png")).toEqual(["nebula.png", "Done"]);
  });

  // image-upload "A message during the reload after an upload".
  it("applies a message during the reload after an upload over its answer", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    const library = showFed(feed);
    await answer(
      server,
      0,
      asset("a1", "nebula.png", { processing: "running" }),
    );
    library.reload();
    deliver(
      feed,
      message(
        asset("a1", "nebula.png", { processing: "satisfied", preview: true }),
      ),
    );
    await answer(
      server,
      1,
      asset("a1", "nebula.png", { processing: "running" }),
    );
    expect(caption("nebula.png")).toEqual(["nebula.png", "Done"]);
    expect(imageOf("nebula.png")).toBe("/api/assets/a1/preview");
  });

  // image-upload "A message just after the list answers".
  it("applies a message that arrives before React shows the list's answer", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    await act(async () => {
      server
        .request(0)
        .answer(listOf(asset("a1", "nebula.png", { processing: "running" })));
      await server.request(0).promise;
      await flush();
      feed.message(
        message(asset("a1", "nebula.png", { processing: "satisfied" })),
      );
    });
    expect(caption("nebula.png")).toEqual(["nebula.png", "Done"]);
  });

  it("ignores a message it cannot use, and keeps its list", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    await answer(server, 0, asset("a1", "nebula.png"));
    deliver(
      feed,
      "not json",
      '{"type":"other"}',
      message(asset("a1", "nebula.png", { processing: "finished" })),
    );
    expect(names()).toEqual(["nebula.png"]);
    expect(caption("nebula.png")).toEqual(["nebula.png", "Pending"]);
    expect(screen.queryByText(/could not be loaded/)).toBeNull();
  });

  it("ignores a message while it shows its library error", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    await act(async () => {
      server.request(0).answer(Response.json({}, { status: 503 }));
      await server.request(0).promise;
      await flush();
    });
    await screen.findByText(/could not be loaded/);
    deliver(feed, message(asset("a1", "nebula.png")));
    screen.getByText(/could not be loaded/);
    screen.getByRole("button", { name: "Retry" });
    expect(names()).toEqual([]);
  });

  // image-upload "A message with an empty media type".
  it("ignores a message whose media type is empty", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    await answer(server, 0, asset("a1", "nebula.png"));
    deliver(
      feed,
      message({
        ...asset("a1", "nebula.png", { processing: "satisfied" }),
        media_type: "",
      }),
    );
    expect(caption("nebula.png")).toEqual(["nebula.png", "Pending"]);
    expect(screen.queryByText(/could not be loaded/)).toBeNull();
  });

  const frame = (options: { processing?: string; preview?: boolean } = {}) => ({
    ...asset("a4", "m42.fits", options),
    media_type: "image/fits",
  });

  // image-upload "A frame's preview arrives".
  it("shows a frame's preview once a message gives it", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    await answer(server, 0, frame({ processing: "satisfied" }));
    screen.getByText("No preview yet.");
    deliver(feed, message(frame({ processing: "satisfied", preview: true })));
    expect(imageOf("m42.fits")).toBe("/api/assets/a4/preview");
    expect(screen.queryByText("No preview yet.")).toBeNull();
  });

  it("keeps a frame's preview when a later message names none", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    await answer(server, 0, frame({ processing: "satisfied", preview: true }));
    deliver(feed, message(frame({ processing: "satisfied" })));
    expect(imageOf("m42.fits")).toBe("/api/assets/a4/preview");
    expect(screen.queryByText("No preview yet.")).toBeNull();
  });

  // image-upload "An older message does not hide a preview".
  it("keeps a preview that an older message names no preview for", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    deliver(feed, message(asset("a3", "m42.tif", { processing: "running" })));
    await answer(
      server,
      0,
      asset("a3", "m42.tif", { processing: "running", preview: true }),
    );
    expect(imageOf("m42.tif")).toBe("/api/assets/a3/preview");
    expect(caption("m42.tif")).toEqual(["m42.tif", "Running"]);
  });

  // image-upload "An older message does not take the state back".
  it("ignores an older message's state for the same version", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    deliver(
      feed,
      message(asset("a1", "nebula.png", { processing: "pending" })),
    );
    await answer(
      server,
      0,
      asset("a1", "nebula.png", { processing: "running" }),
    );
    expect(caption("nebula.png")).toEqual(["nebula.png", "Running"]);
  });

  // image-upload "A message for another version replaces the image".
  it("replaces the image whole for a message about another version", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    await answer(
      server,
      0,
      asset("a3", "m42.tif", { processing: "satisfied", preview: true }),
    );
    deliver(
      feed,
      message(
        asset("a3", "m42.tif", { processing: "pending", version: "a3-w" }),
      ),
    );
    expect(imageOf("m42.tif")).toBe("/api/assets/a3/original");
    expect(caption("m42.tif")).toEqual(["m42.tif", "Pending"]);
  });

  // image-upload "A message for another version replaces the image": the
  // new version's original shows even where the old one could not.
  it("shows a new version whose original keeps the address of one that failed", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    await answer(server, 0, asset("a3", "m42.tif"));
    fireEvent.error(screen.getByRole("img", { name: "m42.tif" }));
    screen.getByText("This image could not be displayed.");
    deliver(feed, message(asset("a3", "m42.tif", { version: "a3-w" })));
    expect(imageOf("m42.tif")).toBe("/api/assets/a3/original");
    expect(screen.queryByText("This image could not be displayed.")).toBeNull();
  });

  // image-upload "The socket comes back".
  it("loads the list again when the socket opens, and shows its answer", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    await answer(
      server,
      0,
      asset("a1", "nebula.png", { processing: "running" }),
    );
    act(() => {
      feed.opened();
    });
    expect(server.requests).toHaveLength(2);
    expect(caption("nebula.png")).toEqual(["nebula.png", "Running"]);
    await answer(
      server,
      1,
      asset("a1", "nebula.png", { processing: "satisfied" }),
    );
    expect(caption("nebula.png")).toEqual(["nebula.png", "Done"]);
  });

  // image-upload "A late answer from the load the socket replaced".
  it("lets a late answer from the load the socket replaced change nothing", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    const library = showFed(feed);
    await answer(
      server,
      0,
      asset("a1", "nebula.png", { processing: "running" }),
    );
    library.reload();
    await act(async () => {
      feed.opened();
      server.request(1).answer(Response.json({}, { status: 503 }));
      await server.request(1).promise;
      await flush();
    });
    expect(screen.queryByText(/could not be loaded/)).toBeNull();
    expect(caption("nebula.png")).toEqual(["nebula.png", "Running"]);
    await answer(
      server,
      2,
      asset("a1", "nebula.png", { processing: "satisfied" }),
    );
    expect(screen.queryByText(/could not be loaded/)).toBeNull();
    expect(caption("nebula.png")).toEqual(["nebula.png", "Done"]);
  });

  it("drops the messages kept for the load the socket replaced", async () => {
    const server = heldLists();
    const feed = createLibraryFeed();
    showFed(feed);
    deliver(feed, message(asset("a2", "m31.jpg")));
    act(() => {
      feed.opened();
    });
    await answer(server, 1, asset("a1", "nebula.png"));
    expect(names()).toEqual(["nebula.png"]);
  });
});

import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { InBar } from "./Bar.tsx";
import {
  imageUrlOf,
  noPreviewYet,
  processingWordOf,
  type ProcessingWord,
} from "./entry.ts";
import ImageViewer from "./ImageViewer.tsx";
import { Link } from "./navigation.tsx";
import "./AssetPage.css";

// A count is a whole number from 0 to Number.MAX_SAFE_INTEGER; a decimal is
// any finite number; a text is the string as the server gives it. A
// timestamp keeps only the text the page shows, `YYYY-MM-DD hh:mm:ss UTC`,
// taken from the server's text without `Date`, so no time zone touches it.
type Fact = { label: string; unit: string } & (
  | { type: "count"; value: number }
  | { type: "decimal"; value: number }
  | { type: "text"; value: string }
  | { type: "timestamp"; value: string }
);

interface Asset {
  name: string;
  // The address the image shows from: its preview, or else its original.
  imageUrl: string;
  // Whether the current version has a preview.
  hasPreview: boolean;
  // The current version's media type, such as `image/png`.
  mediaType: string;
  facts: Fact[];
  // The word for its processing state, as of the page's last load.
  processing: ProcessingWord;
  // Why processing needs attention, in the server's order; shown only in
  // that state.
  messages: string[];
}

type Page = "loading" | "not-found" | "failed" | Asset;

// A request that the server refused because the session has ended.
const sessionEnded = Symbol("session ended");

// Grouped with commas in every locale, as DESIGN.md shows the values.
const numbers = new Intl.NumberFormat("en-US");

// A decimal keeps at most 6 significant digits and drops trailing zeros.
const decimals = new Intl.NumberFormat("en-US", {
  maximumSignificantDigits: 6,
});

// Past these bounds a decimal shows in scientific notation, as JavaScript's
// own number-to-text does, so a damaged value stays short.
const decimalsAtExtremes = new Intl.NumberFormat("en-US", {
  maximumSignificantDigits: 6,
  notation: "scientific",
});

// A count with every digit, a decimal to at most 6 significant digits, a
// text as written, and a timestamp as the text kept for it.
function formatValue(fact: Fact): string {
  if (fact.type === "count") return numbers.format(fact.value);
  if (fact.type === "text" || fact.type === "timestamp") {
    throw new Error("not implemented: showing text and timestamp values");
  }
  // Adding zero turns -0, which another Operator may propose, into 0.
  const value = fact.value + 0;
  const size = Math.abs(value);
  return size >= 1e21 || (size < 1e-6 && size !== 0)
    ? decimalsAtExtremes.format(value)
    : decimals.format(value);
}

function isObject(body: unknown): body is Record<string, unknown> {
  return typeof body === "object" && body !== null;
}

// The common names of the media types this page knows. Any other media type
// shows as the server gives it.
const formats: Record<string, string> = {
  "image/png": "PNG",
  "image/jpeg": "JPEG",
  "image/tiff": "TIFF",
  "image/fits": "FITS",
};

function formatOf(mediaType: string): string {
  return Object.hasOwn(formats, mediaType) ? formats[mediaType] : mediaType;
}

// RFC 3339 text in UTC: a date, `T`, a time to the second, an optional
// fraction and `Z`.
const utcTimestamp =
  /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(?:\.\d+)?Z$/;

function daysInMonth(year: number, month: number): number {
  if (month === 2) {
    const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
    return leap ? 29 : 28;
  }
  return [4, 6, 9, 11].includes(month) ? 30 : 31;
}

// The text the page shows for a timestamp, `YYYY-MM-DD hh:mm:ss UTC`, or
// null when `value` is not UTC text for a date and time that exists from
// year 1 to 9999. The fraction is dropped, not rounded. It never goes
// through `Date`, which accepts other forms and changes years 0 to 99.
function timestampText(value: string): string | null {
  const match = utcTimestamp.exec(value);
  if (match === null) return null;
  const [year, month, day, hour, minute, second] = match
    .slice(1, 7)
    .map(Number);
  const exists =
    year >= 1 &&
    month >= 1 &&
    month <= 12 &&
    day >= 1 &&
    day <= daysInMonth(year, month) &&
    hour <= 23 &&
    minute <= 59 &&
    second <= 59;
  if (!exists) return null;
  return `${value.slice(0, 10)} ${value.slice(11, 19)} UTC`;
}

// The fact a facet's type and value make, or null when the value does not
// fit the type. Any type but these four fits nothing.
function fact(
  label: string,
  unit: string,
  type: unknown,
  value: unknown,
): Fact | null {
  if (type === "count" || type === "decimal") {
    if (typeof value !== "number") return null;
    const fitting =
      type === "count"
        ? Number.isSafeInteger(value) && value >= 0
        : Number.isFinite(value);
    return fitting ? { label, unit, type, value } : null;
  }
  if (typeof value !== "string") return null;
  if (type === "text") return { label, unit, type, value };
  if (type === "timestamp") {
    const text = timestampText(value);
    return text === null ? null : { label, unit, type, value: text };
  }
  return null;
}

// The facts of a facet list, or null when any item is not a fact. Only the
// label, type, value and unit are kept: the page shows no provenance.
function facts(list: unknown): Fact[] | null {
  if (!Array.isArray(list)) return null;
  const found: Fact[] = [];
  for (const item of list as unknown[]) {
    if (
      !isObject(item) ||
      typeof item.name !== "string" ||
      typeof item.label !== "string" ||
      typeof item.unit !== "string"
    ) {
      return null;
    }
    const next = fact(item.label, item.unit, item.type, item.value);
    if (next === null) return null;
    found.push(next);
  }
  return found;
}

// The messages of a list, or null when it is not a list of text.
function messages(list: unknown): string[] | null {
  if (!Array.isArray(list)) return null;
  const found: string[] = [];
  for (const item of list as unknown[]) {
    if (typeof item !== "string") return null;
    found.push(item);
  }
  return found;
}

// The Asset in a body, or null when the body is not this page's Asset with
// its media type, facets and processing state. The image is fetched only from this Asset's own
// preview route, or else its original route, and the name, media type and
// labels are only ever shown as text.
function assetOf(body: unknown, id: string): Asset | null {
  if (!isObject(body) || !isObject(body.asset)) return null;
  const { asset } = body;
  const original = `/api/assets/${id}/original`;
  if (
    asset.id !== id ||
    typeof asset.name !== "string" ||
    asset.original_url !== original ||
    typeof asset.media_type !== "string" ||
    asset.media_type === ""
  ) {
    return null;
  }
  const list = facts(asset.facets);
  if (!list) return null;
  const imageUrl = imageUrlOf(id, asset.preview_url);
  if (imageUrl === null) return null;
  const processing = processingWordOf(asset.processing);
  if (processing === null) return null;
  const said = messages(asset.processing_messages);
  if (said === null) return null;
  return {
    name: asset.name,
    imageUrl,
    hasPreview: asset.preview_url !== null,
    mediaType: asset.media_type,
    facts: list,
    processing,
    messages: said,
  };
}

async function fetchAsset(
  id: string,
  signal: AbortSignal,
): Promise<Page | typeof sessionEnded> {
  try {
    const response = await fetch(`/api/assets/${id}`, { signal });
    if (response.status === 401) return sessionEnded;
    if (response.status === 404) return "not-found";
    if (response.status !== 200) return "failed";
    return assetOf(await response.json(), id) ?? "failed";
  } catch {
    return "failed";
  }
}

function LibraryLink({ className }: { className?: string }) {
  return (
    <Link className={className} to="/">
      Library
    </Link>
  );
}

// The image, whole and uncropped. When the browser cannot show it, or it is
// a frame with no preview yet, a 3:2 frame says so, and the name and facts
// stay beside it. Once it has loaded,
// `Expand`, or a click on the image, expands it into the image viewer, which
// draws from this same `<img>` (design decisions 1 and 6).
function Picture({ asset }: { asset: Asset }) {
  const [state, setState] = useState<"loading" | "loaded" | "broken">(
    "loading",
  );
  const [image, setImage] = useState<HTMLImageElement | null>(null);
  const [expanded, setExpanded] = useState(false);
  // Each expand renders a new viewer, so it opens at fit.
  const [session, setSession] = useState(0);
  const expandRef = useRef<HTMLButtonElement>(null);
  const wasExpandedRef = useRef(false);

  // On collapse, once the dialog has closed, focus returns to `Expand`, also
  // when the image was expanded by a click (D14).
  useLayoutEffect(() => {
    if (wasExpandedRef.current && !expanded) expandRef.current?.focus();
    wasExpandedRef.current = expanded;
  }, [expanded]);

  const loaded = state === "loaded" && image !== null;
  function expand() {
    if (!loaded) return;
    setSession((value) => value + 1);
    setExpanded(true);
  }
  const collapse = useCallback(() => {
    setExpanded(false);
  }, []);

  return (
    <figure className="asset-frame">
      {noPreviewYet(asset.mediaType, asset.hasPreview) ? (
        <p className="asset-broken">No preview yet.</p>
      ) : state === "broken" ? (
        <p className="asset-broken">This image could not be displayed.</p>
      ) : (
        <img
          className={loaded ? "asset-image asset-image-loaded" : "asset-image"}
          ref={setImage}
          src={asset.imageUrl}
          alt={asset.name}
          onLoad={() => {
            setState("loaded");
          }}
          onError={() => {
            setState("broken");
          }}
          onClick={expand}
        />
      )}
      {loaded && (
        <>
          <div className="viewer-bar asset-expand">
            <button
              className="button-quiet button-compact"
              type="button"
              ref={expandRef}
              onClick={expand}
            >
              Expand
            </button>
          </div>
          <ImageViewer
            key={session}
            image={image}
            open={expanded}
            onCollapse={collapse}
          />
        </>
      )}
    </figure>
  );
}

// The facts: the Format line first, from the media type, then one line per
// facet in the server's order. Under them, the `Processing` line, and, when
// processing needs attention, each of its messages as text.
function Details({ asset }: { asset: Asset }) {
  return (
    <section className="asset-details" aria-label="Details">
      <h2 className="asset-name">{asset.name}</h2>
      <dl className="asset-facts">
        <div className="asset-fact">
          <dt>Format</dt>
          <dd>{formatOf(asset.mediaType)}</dd>
        </div>
        {asset.facts.map((fact, index) => (
          // Two values of one facet may share a label, so the list's own
          // order keys them. The list never reorders while it shows.
          // eslint-disable-next-line @eslint-react/no-array-index-key
          <div className="asset-fact" key={index}>
            <dt>{fact.label}</dt>
            <dd>
              {formatValue(fact)}
              {fact.unit !== "" && ` ${fact.unit}`}
            </dd>
          </div>
        ))}
      </dl>
      <div className="asset-processing">
        <dl className="asset-facts">
          <div className="asset-fact">
            <dt>Processing</dt>
            <dd>{asset.processing}</dd>
          </div>
        </dl>
        {asset.processing === "Needs attention" &&
          asset.messages.length > 0 && (
            <ul
              className="asset-messages"
              aria-label="Why processing needs attention"
            >
              {asset.messages.map((message, index) => (
                // The messages never reorder while they show.
                // eslint-disable-next-line @eslint-react/no-array-index-key
                <li key={index}>{message}</li>
              ))}
            </ul>
          )}
      </div>
    </section>
  );
}

// One Asset at its own address, with the facts Sidereal has recorded about
// it, in the Side column layout that DESIGN.md describes. Render it with
// `key={id}`, so another Asset starts from `Loading the image…`.
function AssetPage({
  id,
  onSessionLost,
  notice,
  children,
}: {
  // The Asset's id, from the page's address.
  id: string;
  // Called when the server says the session has ended.
  onSessionLost: () => void;
  // A fixed message from the account, such as a failed sign-out.
  notice?: string | null;
  // The account's items, shown at the end of the top bar.
  children?: ReactNode;
}) {
  const [page, setPage] = useState<Page>("loading");
  // Each change asks the server again.
  const [generation, setGeneration] = useState(0);

  useEffect(() => {
    // Aborted when the page goes away or asks again, so a late answer never
    // shows data the user can no longer see.
    const controller = new AbortController();
    void fetchAsset(id, controller.signal).then((result) => {
      if (controller.signal.aborted) return;
      if (result === sessionEnded) onSessionLost();
      else setPage(result);
    });
    return () => {
      controller.abort();
    };
  }, [id, generation, onSessionLost]);

  function retry() {
    setPage("loading");
    setGeneration((value) => value + 1);
  }

  return (
    <article className="asset-page" aria-label="Asset">
      <InBar at="start">
        <LibraryLink className="asset-crumb" />
      </InBar>
      <InBar at="end">{children}</InBar>
      {notice && <p className="asset-status">{notice}</p>}
      {page === "loading" && <p className="asset-status">Loading the image…</p>}
      {page === "not-found" && (
        <p className="asset-status">
          This image is not in the library. <LibraryLink />
        </p>
      )}
      {page === "failed" && (
        <p className="asset-status">
          The image could not be loaded.{" "}
          <button className="button-quiet" type="button" onClick={retry}>
            Retry
          </button>
        </p>
      )}
      {typeof page === "object" && (
        <div className="asset">
          <Picture asset={page} />
          <Details asset={page} />
        </div>
      )}
    </article>
  );
}

export default AssetPage;

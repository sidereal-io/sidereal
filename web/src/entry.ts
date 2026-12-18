// One Asset as the Library shows it.
export interface Entry {
  id: string;
  name: string;
  // The version the entry describes. A preview belongs to one version.
  currentVersionId: string;
  originalUrl: string;
  // The address the image shows from: its preview, or else its original.
  imageUrl: string;
  // Its processing state, as the server sends it.
  processing: ProcessingState;
  // The word for that state.
  state: ProcessingWord;
}

// The word the screens show for each processing state the server sends.
const PROCESSING_WORDS = {
  pending: "Pending",
  running: "Running",
  blocked: "Blocked",
  satisfied: "Done",
  needs_attention: "Needs attention",
} as const;

export type ProcessingState = keyof typeof PROCESSING_WORDS;
export type ProcessingWord = (typeof PROCESSING_WORDS)[ProcessingState];

// The word for a `processing` value, or null when it is not one of the
// five states the server sends.
export function processingWordOf(value: unknown): ProcessingWord | null {
  return typeof value === "string" && Object.hasOwn(PROCESSING_WORDS, value)
    ? PROCESSING_WORDS[value as ProcessingState]
    : null;
}

// An original is always fetched from this server's API, never from an
// address the list names elsewhere, and only from its own Asset's route.
const ORIGINAL_URL = /^\/api\/assets\/[\w-]+\/original$/;

export function isObject(body: unknown): body is Record<string, unknown> {
  return typeof body === "object" && body !== null;
}

// The address an Asset's image shows from, given its id and its
// `preview_url`: the preview, when it has one, or else the original. Null
// when `preview_url` is neither null nor this Asset's own preview route.
export function imageUrlOf(id: string, previewUrl: unknown): string | null {
  if (previewUrl === null) return `/api/assets/${id}/original`;
  if (previewUrl === `/api/assets/${id}/preview`) return previewUrl;
  return null;
}

// One Asset entry, as the list and a repeat upload's answer hold it, or
// null when it is not a valid entry. Nothing else from it is kept, and the
// name is only ever shown as text.
export function toEntry(item: unknown): Entry | null {
  if (
    !isObject(item) ||
    typeof item.id !== "string" ||
    typeof item.name !== "string" ||
    typeof item.current_version_id !== "string" ||
    typeof item.original_url !== "string" ||
    !ORIGINAL_URL.test(item.original_url) ||
    item.original_url !== `/api/assets/${item.id}/original`
  ) {
    return null;
  }
  const imageUrl = imageUrlOf(item.id, item.preview_url);
  if (imageUrl === null) return null;
  const state = processingWordOf(item.processing);
  if (state === null) return null;
  return {
    id: item.id,
    name: item.name,
    currentVersionId: item.current_version_id,
    originalUrl: item.original_url,
    imageUrl,
    processing: item.processing as ProcessingState,
    state,
  };
}

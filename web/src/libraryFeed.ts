import type { SocketFeed } from "./eventsSocket.ts";

// The events socket's openings and messages for one signed-in view, passed
// on to whichever Library is subscribed. A Library that is not mounted, as
// while the asset page shows, gets nothing; it loads the list when it
// mounts.
export interface LibraryFeed extends SocketFeed {
  // Pass each later opening and message to `listener`, until the returned
  // function is called.
  subscribe(listener: SocketFeed): () => void;
}

export function createLibraryFeed(): LibraryFeed {
  const listeners = new Set<SocketFeed>();
  return {
    opened() {
      for (const listener of [...listeners]) listener.opened();
    },
    message(data) {
      for (const listener of [...listeners]) listener.message(data);
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}

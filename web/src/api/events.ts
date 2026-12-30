import { key } from "./key";
import type { Change } from "./types";

/** Who listens to the server. */
export interface Listener {
  /** The link is up, or up again: what is shown may be old. */
  onOpen: () => void;
  /** The server does not answer. The browser tries again by itself. */
  onLost: () => void;
  onChange: (change: Change) => void;
}

/** Listens to the changes of every conversation. Returns what ends it. */
export function listen({ onOpen, onLost, onChange }: Listener): () => void {
  // It cannot send a header.
  const source = new EventSource(`/api/events?key=${key()}`);
  source.onopen = onOpen;
  source.onerror = onLost;
  source.onmessage = (event: MessageEvent<string>) => onChange(JSON.parse(event.data) as Change);
  return () => source.close();
}

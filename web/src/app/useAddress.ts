import { useSyncExternalStore } from "react";

const subscribe = (tell: () => void): (() => void) => {
  window.addEventListener("hashchange", tell);
  return () => window.removeEventListener("hashchange", tell);
};

/** Opens a conversation, or a new request. The address says which: it can be kept, and "back" works. */
export const open = (id: string | null): void => {
  window.location.hash = id ?? "";
  // The event of the browser comes later: what follows must already find the page it asked for.
  window.dispatchEvent(new Event("hashchange"));
};

/** The open conversation, `null` on a new request. */
export function useAddress(): string | null {
  return useSyncExternalStore(subscribe, () => window.location.hash.slice(1) || null);
}

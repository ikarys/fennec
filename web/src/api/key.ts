/** The header the server reads the key from. */
export const HEADER = "x-fennec-key";
/** Name under which it is remembered. No other address can read it, the one of a page made by the agent included. */
const KEPT = "key";
/** Said to the page when the server refuses the key. */
const REFUSED = "fennec:refused";

/** The key that proves to the server that a request comes from the user's browser. */
export const key = (): string => localStorage.getItem(KEPT) ?? "";

/** Remembers the key. */
export const keepKey = (given: string): void => localStorage.setItem(KEPT, given.trim());

/** Takes the key from the address the server printed, and leaves nothing of it there. */
export function takeKey(): void {
  const given = /^#key=(\w+)$/.exec(window.location.hash)?.[1];
  if (given === undefined) return;
  keepKey(given);
  window.history.replaceState(null, "", window.location.pathname);
}

/** Tells the page that the server refused the key. */
export const refuse = (why: string): void => void window.dispatchEvent(new CustomEvent(REFUSED, { detail: why }));

/** Hears about it. Returns what ends it. */
export function onRefused(hear: (why: string) => void): () => void {
  const listener = (event: Event): void => hear((event as CustomEvent<string>).detail);
  window.addEventListener(REFUSED, listener);
  return () => window.removeEventListener(REFUSED, listener);
}

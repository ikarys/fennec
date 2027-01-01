import { useSyncExternalStore } from "react";

/** The part of the address that says the factory. */
const FACTORY = "factory";
/** A work of the factory, opened from there. */
const WORK = `${FACTORY}/work/`;

const subscribe = (tell: () => void): (() => void) => {
  window.addEventListener("hashchange", tell);
  return () => window.removeEventListener("hashchange", tell);
};

const address = (): string => window.location.hash.slice(1);

/** How many times the page was sent somewhere, the place it was in included. */
let trips = 0;

const go = (to: string): void => {
  trips += 1;
  window.location.hash = to;
  // The event of the browser comes later: what follows must already find the page it asked for.
  window.dispatchEvent(new Event("hashchange"));
};

/** Opens a conversation, or a new request. The address says which: it can be kept, and "back" works. */
export const open = (id: string | null): void => go(id ?? "");

/** Opens a work without leaving the factory. */
export const openWork = (id: string): void => go(WORK + id);

/** What is looked at in the factory: an agent, a workflow, a task, or everything. */
export type Looked = "" | `agent/${string}` | `flow/${string}` | `task/${string}`;

/** Looks at the factory. */
export const openFactory = (what: Looked = ""): void => go(what === "" ? FACTORY : `${FACTORY}/${what}`);

/** The conversation in an address, `null` for none. */
const conversation = (at: string): string | null => {
  if (at.startsWith(WORK)) return at.slice(WORK.length);
  return at === "" || at.split("/")[0] === FACTORY ? null : at;
};

/** The open conversation, `null` on a new request and in the lists of the factory. */
export function useAddress(): string | null {
  return useSyncExternalStore(subscribe, () => conversation(address()));
}

/** Where the user is in the factory: "" for everything, `agent/…`, `flow/…`, `task/…` or `work/…`. `null` elsewhere. */
export function useFactoryAddress(): string | null {
  return useSyncExternalStore(subscribe, () => {
    const [head, ...rest] = address().split("/");
    return head === FACTORY ? rest.join("/") : null;
  });
}

/** Remembers where the user is. The answer says whether they are still there, and asked for no other page since. */
export const stay = (): (() => boolean) => {
  const [from, trip] = [address(), trips];
  return () => trips === trip && address() === from;
};

/** Whether the address asks for nothing. */
export const isBlank = (): boolean => address() === "";

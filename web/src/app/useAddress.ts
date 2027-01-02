import { useRef, useSyncExternalStore } from "react";

/** The part of the address that says the factory. */
const FACTORY = "factory";
/** A work of the factory, opened from there. */
const WORK = `${FACTORY}/work/`;

/** The screens that are about no conversation. */
const SCREENS = ["insight", "usage", "settings"] as const;
type Alone = (typeof SCREENS)[number];

/** Which of these an address shows, `null` for none. */
const alone = (at: string): Alone | null => SCREENS.find((screen) => screen === at.split("/")[0]) ?? null;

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

/** Shows a screen that is about no conversation, or one section of it. */
export const openScreen = (screen: Alone, section = ""): void => go(section === "" ? screen : `${screen}/${section}`);

/** The conversation in an address, `null` for none. */
const conversation = (at: string): string | null => {
  if (at.startsWith(WORK)) return at.slice(WORK.length);
  return at === "" || at.split("/")[0] === FACTORY ? null : at;
};

/**
 * The open conversation, `null` on a new request and in the lists of the factory. On a screen that is about none, the one
 * before stays open behind it: what is typed there is not lost.
 */
export function useAddress(): string | null {
  const at = useSyncExternalStore(subscribe, address);
  const before = useRef<string | null>(null);
  if (alone(at) === null) before.current = conversation(at);
  return before.current;
}

/** The screen that is shown over the conversations and the factory, and its section. `null` for none. */
export function useScreenAddress(): { screen: Alone; section: string } | null {
  const at = useSyncExternalStore(subscribe, address);
  const screen = alone(at);
  return screen && { screen, section: at.slice(screen.length + 1) };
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

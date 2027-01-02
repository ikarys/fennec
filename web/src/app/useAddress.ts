import { useEffect, useMemo, useRef, useSyncExternalStore } from "react";
import { put, putBeside, readSides, without, writeSides } from "./sides";
import type { Sides } from "./sides";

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

/** The sides in an address, `null` where there are none: in the lists of the factory, and on a screen that is about no conversation. */
const sidesAt = (at: string): Sides | null => {
  if (at.startsWith(WORK)) return { ids: [at.slice(WORK.length)], on: 0 };
  return alone(at) !== null || at.split("/")[0] === FACTORY ? null : readSides(at);
};

/** Where the user was among the sessions, to come back to it from another screen. */
let desk = "";

/** The sides that what is opened now goes to. */
const around = (): Sides => (address().startsWith(FACTORY) ? null : sidesAt(address())) ?? readSides(desk);

/** How many times a side that held a conversation was sent somewhere, to where it already was included. */
const trips = new Map<string, number>();

const tell = (): void => {
  // The event of the browser comes later: what follows must already find the page it asked for.
  window.dispatchEvent(new Event("hashchange"));
};

/** Goes somewhere. `from`: what the user leaves by that, everything that is shown unless told. */
const go = (to: string, from = sidesAt(address())?.ids ?? []): void => {
  for (const id of from) trips.set(id, (trips.get(id) ?? 0) + 1);
  window.location.hash = to;
  tell();
};

/** Goes to these sides, for what was asked at the one acted on. */
const arrange = (next: Sides): void => {
  const now = sidesAt(address());
  const asked = next.ids[next.on];
  // Turning to the other side leaves nothing. Asking again for what is there is a trip.
  const from = now?.ids.filter((id) => !next.ids.includes(id) || (id === asked && id === now.ids[now.on]));
  go(writeSides(next), from);
};

/** Opens a conversation, or a new request, at the side the user is in. The address says which: it can be kept, and "back" works. */
export const open = (id: string | null): void => arrange(put(around(), id ?? ""));

/** Opens a conversation beside the one the user is in, or at the side that is told: 0 is the left. */
export const openBeside = (id: string, side?: number): void => arrange(putBeside(around(), id, side));

/** Takes conversations away from the screen: the one beside has all the room again. */
export const close = (...ids: string[]): void => {
  desk = writeSides(without(readSides(desk), ids));
  const now = sidesAt(address());
  if (now?.ids.some((id) => ids.includes(id))) go(writeSides(without(now, ids)), ids);
};

/** The keys act on this one from now on. "Back" does not go through it. */
export const turnTo = (id: string): void => {
  const now = sidesAt(address());
  const on = now?.ids.indexOf(id) ?? -1;
  if (now === null || on < 0 || on === now.on) return;
  window.history.replaceState(null, "", `#${writeSides({ ids: now.ids, on })}`);
  tell();
};

/** What was made for a conversation takes its side, whatever side the user is in. */
export const replace = (from: string, id: string): void => {
  const now = sidesAt(address());
  if (now === null || now.ids.includes(id)) return open(id);
  go(writeSides({ ...now, ids: now.ids.map((one) => (one === from ? id : one)) }), [from]);
};

/** Goes back to the sessions, as they were left. */
export const openSessions = (): void => go(desk);

/** The conversation the user is in, `null` for none. The page can be late on it. */
export const here = (): string | null => {
  const now = sidesAt(address());
  return now?.ids[now.on] || null;
};

/** Opens a work without leaving the factory. */
export const openWork = (id: string): void => go(WORK + id);

/** What is looked at in the factory: an agent, a workflow, a task, or everything. */
export type Looked = "" | `agent/${string}` | `flow/${string}` | `task/${string}`;

/** Looks at the factory. */
export const openFactory = (what: Looked = ""): void => go(what === "" ? FACTORY : `${FACTORY}/${what}`);

/** Shows a screen that is about no conversation, or one section of it. */
export const openScreen = (screen: Alone, section = ""): void => go(section === "" ? screen : `${screen}/${section}`);

/**
 * What is on the screen: a new request in the lists of the factory. On a screen that is about no conversation, the ones
 * before stay open behind it: what is typed there is not lost.
 */
export function useAddress(): Sides {
  const at = useSyncExternalStore(subscribe, address);
  const before = useRef("");
  if (alone(at) === null) before.current = at;
  const shown = before.current;
  return useMemo(() => sidesAt(shown) ?? readSides(""), [shown]);
}

/** Remembers the sessions on the screen, to come back to them from another one. Not `ready`: they may be something else. */
export function useDesk(ready: boolean): void {
  if (ready) desk = address();
  useEffect(() => () => void (desk = ""), []);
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

/** Remembers that the user is in this conversation. The answer says whether it is still shown, and was sent nowhere since. */
export const stay = (id: string): (() => boolean) => {
  const trip = trips.get(id);
  return () => trips.get(id) === trip && sidesAt(address())?.ids.includes(id) === true;
};

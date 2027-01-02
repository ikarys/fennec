/** What is on the screen: one conversation or two, left then right. */
export interface Sides {
  /** Each one once. "" is a new request. */
  ids: string[];
  /** Which one the keys and the tree act on. */
  on: number;
}

/** Between the two in an address. */
const AND = "+";
/** Before the second one when it is the one acted on. */
const ON = "*";

/** The sides that are written in an address. */
export function readSides(at: string): Sides {
  const written = at.split(AND).slice(0, 2);
  const ids = [...new Set(written.map((id) => (id.startsWith(ON) ? id.slice(ON.length) : id)))];
  return { ids, on: ids.length === 2 && written[1]?.startsWith(ON) ? 1 : 0 };
}

/** The address of these sides. */
export const writeSides = ({ ids, on }: Sides): string => ids.map((id, at) => (at > 0 && at === on ? ON + id : id)).join(AND);

/** Puts a conversation at a side. One that is shown already is only turned to: it is never there twice. */
export function put({ ids, on }: Sides, id: string, at = on): Sides {
  const there = ids.indexOf(id);
  return there >= 0 ? { ids, on: there } : { ids: ids.map((one, side) => (side === at ? id : one)), on: at };
}

/** Puts a conversation beside the one acted on, or at the side that is told. */
export function putBeside(sides: Sides, id: string, at?: number): Sides {
  const { ids, on } = sides;
  if (ids.includes(id) || ids.length === 2) return put(sides, id, at ?? 1 - on);
  const side = at ?? 1;
  return { ids: side === 0 ? [id, ...ids] : [...ids, id], on: side };
}

/** Takes conversations away. Without any left, it is a new request. */
export function without({ ids, on }: Sides, gone: string[]): Sides {
  const left = ids.filter((id) => !gone.includes(id));
  return left.length === 0 ? { ids: [""], on: 0 } : { ids: left, on: Math.max(0, left.indexOf(ids[on] ?? "")) };
}

/** Where the page holds its conversations: it has two places, whatever the side each one is shown at. */
export interface Seats {
  /** What each place holds, `null` for nothing. */
  held: (string | null)[];
  /** The place of each side, left then right. */
  order: number[];
}

export const EMPTY: Seats = { held: [null, null], order: [0] };

/** Seats them again. One that stays keeps its place: what is typed in it and how far it was read are not lost. */
export function seat({ held, order }: Seats, { ids, on }: Sides): Seats {
  const [left = "", right] = ids;
  const placeOf = (id: string): number | null => (held.includes(id) ? held.indexOf(id) : null);
  const first = placeOf(left);
  const second = right === undefined ? null : placeOf(right);
  const place = first ?? (second === null ? (order[right === undefined ? Math.min(on, order.length - 1) : 0] ?? 0) : 1 - second);
  const next = right === undefined ? [place] : [place, 1 - place];
  return { order: next, held: [0, 1].map((one) => ids[next.indexOf(one)] ?? null) };
}

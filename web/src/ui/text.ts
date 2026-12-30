const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** "1 file", "2 files", "2 processes". */
export function plural(count: number, word: string): string {
  if (count === 1) return `${count} ${word}`;
  return `${count} ${word}${/(s|x|ch|sh)$/.test(word) ? "es" : "s"}`;
}

/** Seconds since a time given in Unix seconds. */
const since = (at: number): number => Date.now() / 1000 - at;

/** "3 min ago"; "" for a time that is not set. */
export function ago(at: number): string {
  if (!at) return "";
  const past = since(at);
  if (past < MINUTE) return "just now";
  if (past < HOUR) return `${Math.floor(past / MINUTE)} min ago`;
  if (past < DAY) return `${Math.floor(past / HOUR)} h ago`;
  return `${plural(Math.floor(past / DAY), "day")} ago`;
}

/** "3m", for a line of the tree. */
export function age(at: number): string {
  const past = since(at);
  if (past < MINUTE) return "now";
  if (past < HOUR) return `${Math.floor(past / MINUTE)}m`;
  if (past < DAY) return `${Math.floor(past / HOUR)}h`;
  return `${Math.floor(past / DAY)}d`;
}

/** How long something took, "" when it is not known. */
export function took(from: number, to: number): string {
  if (!from || !to) return "";
  const spent = Math.max(0, Math.round(to - from));
  if (spent < MINUTE) return plural(spent, "second");
  if (spent < HOUR) return plural(Math.round(spent / MINUTE), "minute");
  const minutes = Math.floor((spent % HOUR) / MINUTE);
  const hours = plural(Math.floor(spent / HOUR), "hour");
  return minutes ? `${hours} ${plural(minutes, "minute")}` : hours;
}

/** "12 s", "3 min 4 s": how long something has been running, short. */
export function spent(from: number): string {
  const past = Math.max(0, Math.floor(since(from)));
  return past < MINUTE ? `${past} s` : `${Math.floor(past / MINUTE)} min ${past % MINUTE} s`;
}

/** "1.2k": a number of tokens, short. */
export function kilo(count: number): string {
  if (count < 1000) return String(count);
  if (count < 10_000) return `${(count / 1000).toFixed(1)}k`;
  if (count < 1_000_000) return `${Math.round(count / 1000)}k`;
  return `${(count / 1_000_000).toFixed(1)}M`;
}

/** The words of an error, whatever was thrown. */
export const reason = (error: unknown): string => (error instanceof Error ? error.message : String(error));

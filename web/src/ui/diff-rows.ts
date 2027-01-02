/** A line of a diff, with its number in the file as it was, and as it is. */
export interface DiffRow {
  kind: "new" | "gone" | "same" | "where";
  text: string;
  before: number | null;
  after: number | null;
}

const KINDS: Record<string, DiffRow["kind"]> = { "+": "new", "-": "gone", "@": "where" };

/** The lines of a unified diff of one file. What is no diff, a word about the file for one, has no numbers. */
export function rowsOf(diff: string): DiffRow[] {
  let [before, after] = [0, 0];
  // The two names at the top repeat what is written above.
  const lines = diff.trimEnd().split("\n").filter((line, at) => at > 1 || !/^(---|\+\+\+) /.test(line));
  return lines.map((line) => {
    const kind = KINDS[line.charAt(0)] ?? "same";
    if (kind === "where") {
      const [, old = "0", now = "0"] = /^@@ -(\d+)(?:,\d+)? \+(\d+)/.exec(line) ?? [];
      [before, after] = [Number(old), Number(now)];
      return { kind, text: line, before: null, after: null };
    }
    const counted = before + after > 0 && !line.startsWith("\\");
    const row = { kind, text: counted ? line.slice(1) : line, before: null, after: null };
    if (!counted) return row;
    return { ...row, before: kind === "new" ? null : before++, after: kind === "gone" ? null : after++ };
  });
}

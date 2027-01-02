/** What is being typed that the server may know how to end. */
export interface Calling {
  /** What to ask the server about. */
  typed: string;
  /** Replaces it in the line with what was picked. Gives the line, and where the caret goes. */
  put: (picked: string) => { text: string; caret: number };
}

/** A word that starts with `@`, up to the caret. Not an address: nothing but a blank or a bracket comes before. */
const FILE = /(?:^|[\s(])(@\S*)$/;

/** What is called at the caret: a file anywhere, a command, a place or what runs on the machine at the start of the line. `null` for plain words. */
export function calling(text: string, caret: number): Calling | null {
  const before = text.slice(0, caret);
  const typed = FILE.exec(before)?.[1] ?? (/^(?:[/#]|!(?!\[))/.test(before) ? before : null);
  if (typed === null) return null;
  const start = before.length - typed.length;
  return {
    typed,
    put: (picked) => {
      // The word under the caret goes whole, and one blank is enough.
      const rest = text.slice(caret).replace(/^\S*\s?/, "");
      return { text: text.slice(0, start) + picked + rest, caret: start + picked.length };
    },
  };
}

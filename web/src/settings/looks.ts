import { useState } from "react";

/** A theme. `plain` is what the style sheets of the components say; the others are in `web/src/looks`. */
export type Look = "plain" | "ember" | "role" | "desert";

/** How Fennec looks on this browser. An empty font is the usual one. */
export interface Looks {
  look: Look;
  /** The `color-scheme` of the page: every colour has a light and a dark value, in each look. */
  theme: "dark" | "light" | "light dark";
  text: string;
  code: string;
  /** Size of everything, 1 is the usual one. */
  size: number;
}

/** Name under which the looks are remembered. */
const LOOKS = "looks";
const USUAL: Looks = { look: "role", theme: "dark", text: "", code: "", size: 1 };

/** The looks that were kept, the usual ones for what was not. */
export function keptLooks(): Looks {
  try {
    return { ...USUAL, ...(JSON.parse(localStorage.getItem(LOOKS) ?? "{}") as Partial<Looks>) };
  } catch {
    return USUAL;
  }
}

/** Dresses the page. The style sheets do the rest from these few values. */
export function wear({ look, theme, text, code, size }: Looks): void {
  const { style, dataset } = document.documentElement;
  dataset.look = look;
  style.colorScheme = theme;
  style.setProperty("--zoom", String(size));
  const fonts = { "--text-font": text, "--code-font": code };
  for (const [name, font] of Object.entries(fonts)) {
    if (font === "") style.removeProperty(name);
    // The one name that is a keyword: between quotes it would be looked for among the fonts.
    else style.setProperty(name, font === "system-ui" ? font : JSON.stringify(font));
  }
}

/** The looks, and what changes some of them: at once, and for the next visits. */
export function useLooks(): [Looks, (change: Partial<Looks>) => void] {
  const [looks, setLooks] = useState(keptLooks);
  const change = (some: Partial<Looks>): void => {
    const next = { ...looks, ...some };
    localStorage.setItem(LOOKS, JSON.stringify(next));
    wear(next);
    setLooks(next);
  };
  return [looks, change];
}

/** This computer has the font: text set in it is not as wide as in what would replace it. */
export function hasFont(name: string): boolean {
  const pen = document.createElement("canvas").getContext("2d");
  if (pen === null) return true;
  const wide = (font: string): number => {
    pen.font = `40px ${font}`;
    return pen.measureText("Fennec mil 0O1l").width;
  };
  return ["monospace", "serif"].some((other) => wide(`${JSON.stringify(name)}, ${other}`) !== wide(other));
}

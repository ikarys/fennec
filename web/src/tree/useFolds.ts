import { useState } from "react";

/** Name under which the folded branches are remembered. */
const FOLDED = "foldedBranches";

/** What was folded last time. Something else under this name is as good as nothing. */
function remembered(): Set<string> {
  try {
    return new Set(JSON.parse(localStorage.getItem(FOLDED) ?? "[]") as string[]);
  } catch {
    return new Set();
  }
}

/** The branches the user folded. */
export interface Folds {
  has: (branch: string) => boolean;
  /** Folds or unfolds, or does what `open` says. */
  fold: (branch: string, open?: boolean) => void;
}

/** Keeps the folded branches, on this browser only. */
export function useFolds(): Folds {
  const [folded, setFolded] = useState(remembered);
  const fold = (branch: string, open = folded.has(branch)): void => {
    const next = new Set(folded);
    if (open) next.delete(branch);
    else next.add(branch);
    localStorage.setItem(FOLDED, JSON.stringify([...next]));
    setFolded(next);
  };
  return { has: (branch) => folded.has(branch), fold };
}

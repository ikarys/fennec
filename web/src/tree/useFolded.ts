import { useState } from "react";

/** Name under which it is remembered. */
const FOLDED = "sideFolded";

/** Whether the bar of the sessions is folded, on this browser only, and what folds or unfolds it. */
export function useFolded(): [boolean, () => void] {
  const [folded, setFolded] = useState(() => localStorage.getItem(FOLDED) !== null);
  const turn = (): void => {
    if (folded) localStorage.removeItem(FOLDED);
    else localStorage.setItem(FOLDED, "yes");
    setFolded(!folded);
  };
  return [folded, turn];
}

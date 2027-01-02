import { useEffect } from "react";
import { act } from "../api/client";
import type { Item } from "../api/types";

/** Tells the server that the user has an answer before their eyes: the session is `shown`, and they are in this window. */
export function useSeen(item: Item | null, shown: boolean): void {
  const id = shown && item?.unseen ? item.id : null;
  const updated = item?.updated;
  useEffect(() => {
    if (id === null) return;
    const look = (): void => {
      // A failure needs no word: it stays new, and is told again at the next look.
      if (document.hasFocus()) void act(id, "seen").catch(() => undefined);
    };
    look();
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, [id, updated]);
}

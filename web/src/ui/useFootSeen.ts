import { useCallback, useState } from "react";

/** Whether the decision at the bottom of the card held by `hold` is in sight. Where that cannot be told, it is. */
export function useFootSeen(): { hold: (box: HTMLElement | null) => (() => void) | undefined; seen: boolean } {
  const [seen, setSeen] = useState(true);
  const hold = useCallback((box: HTMLElement | null) => {
    const foot = box?.querySelector(".card__foot");
    if (!foot || typeof IntersectionObserver === "undefined") return undefined;
    const watch = new IntersectionObserver(([last]) => setSeen(last?.isIntersecting ?? true));
    watch.observe(foot);
    return () => watch.disconnect();
  }, []);
  return { hold, seen };
}

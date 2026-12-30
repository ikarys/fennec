import { useCallback, useLayoutEffect, useRef, useState } from "react";
import type { MouseEvent, RefObject } from "react";

/** From how close to its end a view that goes down follows again, in pixels. */
const NEAR = 40;

/** What {@link useFollow} gives. */
export interface Follow<T extends HTMLElement> {
  /** The view that scrolls. */
  view: RefObject<T | null>;
  /** It stays at its end. */
  following: boolean;
  onScroll: () => void;
  /** Opening something is reading it: what comes next must not push it away. */
  onClick: (event: MouseEvent) => void;
  /** Goes to the end and stays there. */
  follow: () => void;
  /** Goes to a place, and stays there unless it is the end. */
  goTo: (top: number) => void;
}

/** Keeps a view at its end while it grows, until the user goes up. `on` is false when it is read from its top. */
export function useFollow<T extends HTMLElement>(on: boolean): Follow<T> {
  const view = useRef<T>(null);
  const top = useRef(0);
  const [following, setFollowing] = useState(true);

  // At every drawing: what grew is only known then.
  useLayoutEffect(() => {
    if (view.current === null) return;
    if (on && following) view.current.scrollTop = view.current.scrollHeight;
    // What folds takes the view up too: only a move from here on is the user's.
    top.current = view.current.scrollTop;
  });

  /** How far the end is. */
  const left = (): number => {
    if (view.current === null) return 0;
    const { scrollHeight, clientHeight, scrollTop } = view.current;
    return scrollHeight - clientHeight - scrollTop;
  };
  return {
    view,
    following,
    onScroll: () => {
      const now = view.current?.scrollTop ?? 0;
      const up = now < top.current;
      top.current = now;
      setFollowing((was) => (up ? left() < 2 : was || left() < NEAR));
    },
    onClick: (event) => {
      if (event.target instanceof Element && event.target.closest("[aria-expanded]") !== null) setFollowing(false);
    },
    follow: useCallback(() => setFollowing(true), []),
    goTo: useCallback((to: number) => {
      if (view.current !== null) view.current.scrollTop = to;
      setFollowing(left() < 2);
    }, []),
  };
}

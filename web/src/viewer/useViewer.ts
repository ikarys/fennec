import { useEffect, useState } from "react";
import type { Item, Page } from "../api/types";
import type { View } from "./Viewer";

/** What {@link useViewer} gives. */
export interface ViewerControls {
  /** What is shown, `null` when nothing is. */
  view: View | null;
  /** Shows a file of the conversation, listed or not. */
  show: (path: string) => void;
  reload: () => void;
  close: () => void;
}

interface Shown {
  id: string;
  path: string;
  /** State of the pages it was opened on. */
  at: number;
  /** How many times the user asked for it again. */
  asked: number;
}

/** Name under which it is remembered that the user closed the viewer on these pages. */
const closedKey = (id: string): string => `closed-${id}`;

/** The page to show after they changed: the same one, unless another answers the last request better. */
function next(pages: Page[], path: string): Page | undefined {
  const same = pages.find((page) => page.path === path);
  return same !== undefined && (same.fresh || pages[0]?.fresh !== true) ? same : pages[0];
}

/** Address of a file: a listed page knows its own, a text has none, the others are in the folder. */
function urlOf(item: Item, path: string): string {
  const page = item.pages.find((one) => one.path === path);
  if (page !== undefined) return page.url;
  return /\.md$/i.test(path) ? "" : item.files_url + path;
}

/** Keeps the viewer on what the agent made: it opens by itself when something is ready, and stays closed once closed. */
export function useViewer(item: Item | null): ViewerControls {
  const [shown, setShown] = useState<Shown | null>(null);
  const current = shown !== null && shown.id === item?.id ? shown : null;

  useEffect(() => {
    if (item === null || item.standing.bucket === "running") return;
    const { id, pages, pages_at: at } = item;
    setShown((was) => {
      if (was?.id === id) {
        if (was.at === at) return was;
        const page = next(pages, was.path);
        return page === undefined ? null : { ...was, path: page.path, at };
      }
      const [first] = pages;
      const wide = window.matchMedia("(min-width: 64rem)").matches;
      const closed = localStorage.getItem(closedKey(id)) === String(at);
      return first !== undefined && wide && !closed ? { id, path: first.path, at, asked: 0 } : null;
    });
  }, [item]);

  const show = (path: string): void => {
    if (item === null) return;
    localStorage.removeItem(closedKey(item.id));
    setShown({ id: item.id, path, at: item.pages_at, asked: (shown?.asked ?? 0) + 1 });
  };
  const close = (): void => {
    if (item !== null) localStorage.setItem(closedKey(item.id), String(item.pages_at));
    setShown(null);
  };
  const view = current && item && {
    path: current.path,
    url: urlOf(item, current.path),
    version: `${current.at} ${current.asked}`,
  };
  return { view, show, reload: () => current && show(current.path), close };
}

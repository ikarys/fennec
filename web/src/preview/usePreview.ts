import { useEffect, useState } from "react";
import type { Item, Page } from "../api/types";

/** What is looked at. */
export interface View {
  path: string;
  /** Its address, "" for a text read through the server. */
  url: string;
  /** Changes when it must be loaded again. */
  version: string;
}

/** What {@link usePreview} gives. */
export interface PreviewControls {
  /** What is looked at, `null` when there is nothing. */
  view: View | null;
  /** Shows a file of the conversation, listed or not. */
  show: (path: string) => void;
  reload: () => void;
}

interface Shown {
  path: string;
  /** State of the pages it was opened on. */
  at: number;
  /** How many times the user asked for it again. */
  asked: number;
}

/** What to show after a change: the same thing, unless another answers the last request better. */
function next(pages: Page[], path: string): Page | undefined {
  const same = pages.find((page) => page.path === path);
  return same !== undefined && (same.fresh || pages[0]?.fresh !== true) ? same : pages[0];
}

/** Address of a file: a listed one knows its own, a text has none, the others are in the folder. */
function urlOf(item: Item, path: string): string {
  const page = item.pages.find((one) => one.path === path);
  if (page !== undefined) return page.url;
  return /\.md$/i.test(path) ? "" : item.files_url + path;
}

/** Keeps the preview of a conversation on what the agent made. What it is making now is not loaded at every step. */
export function usePreview(item: Item): PreviewControls {
  const [shown, setShown] = useState<Shown | null>(null);
  useEffect(() => {
    const { pages, pages_at: at, standing } = item;
    setShown((was) => {
      if (was !== null && (was.at === at || standing.bucket === "running")) return was;
      const page = was === null ? pages[0] : next(pages, was.path);
      return page === undefined ? null : { path: page.path, at, asked: was?.asked ?? 0 };
    });
  }, [item]);

  const show = (path: string): void => setShown((was) => ({ path, at: item.pages_at, asked: (was?.asked ?? 0) + 1 }));
  return {
    view: shown && { path: shown.path, url: urlOf(item, shown.path), version: `${shown.at} ${shown.asked}` },
    show,
    reload: () => shown && show(shown.path),
  };
}

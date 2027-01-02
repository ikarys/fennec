import { useEffect, useState } from "react";
import type { Item } from "../api/types";
import { screenOf, shows } from "./kinds";

/** What is looked at. */
export interface View {
  path: string;
  /** Its address, "" for a text read through the server. */
  url: string;
  /** Changes when it must be loaded again. */
  version: string;
  /** How many times the user asked for something: a mock-up knows itself which of its screens changed. */
  asked: number;
}

/** What {@link usePreview} gives. */
export interface PreviewControls {
  /** What is looked at, `null` until the user picks something. */
  view: View | null;
  /** Shows a file of the conversation, listed or not. */
  show: (path: string) => void;
  /** Shows nothing. */
  close: () => void;
  reload: () => void;
}

interface Shown {
  path: string;
  /** State of the pages it was opened on. */
  at: number;
  /** How many times the user asked for it again. */
  asked: number;
}

/** Address of a file: a listed one knows its own, a text has none, the others are in the folder. */
function urlOf(item: Item, path: string): string {
  const page = item.pages.find((one) => shows(one, path));
  if (page !== undefined) return screenOf(page, path)?.url ?? page.url;
  return /\.md$/i.test(path) ? "" : item.files_url + path;
}

/**
 * Keeps the preview of a conversation on what the user picked. Only a file that is alone opens by itself: there is nothing to
 * pick, and an app would start. What the agent is making now is not loaded at every step. `first` is what was looked at the
 * last time, "" for nothing.
 */
export function usePreview(item: Item, first = ""): PreviewControls {
  const [shown, setShown] = useState<Shown | null>(first === "" ? null : { path: first, at: item.pages_at, asked: 1 });
  useEffect(() => {
    const { pages, pages_at: at, standing } = item;
    const only = pages.length === 1 && pages[0]?.kind !== "app" ? pages[0] : undefined;
    setShown((was) => {
      if (was?.at === at || standing.bucket === "running") return was;
      if (was === null) return only === undefined ? null : { path: only.path, at, asked: 1 };
      return pages.some((one) => shows(one, was.path)) ? { ...was, at } : null;
    });
  }, [item]);

  const show = (path: string): void => setShown((was) => ({ path, at: item.pages_at, asked: (was?.asked ?? 0) + 1 }));
  return {
    view: shown && { path: shown.path, url: urlOf(item, shown.path), version: `${shown.at} ${shown.asked}`, asked: shown.asked },
    show,
    close: () => setShown(null),
    reload: () => shown && show(shown.path),
  };
}

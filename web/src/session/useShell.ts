import { useState } from "react";
import type { Item } from "../api/types";
import type { ItemPageProps, Side } from "../item/ItemPage";

/** What is shown beside a session: a terminal, what a server prints, its preview or its files. */
interface Shown {
  /** Which session, `null` for nothing. */
  of: string | null;
  /** The server whose output it is, `null` for anything else. */
  server: number | null;
  /** The file that is looked at, "" for none yet. `null` when it is not the preview. */
  path: string | null;
  /** It is the files of the session. */
  files?: boolean;
  /** How many times it was asked for. */
  asked: number;
}

const HIDDEN: Shown = { of: null, server: null, path: null, asked: 0 };

/** What stands beside the sessions, and what opens it. */
export interface Shell {
  shown: Shown;
  /** Whether it is there for this session. A server that was removed prints nothing. */
  isFor: (id: string | null, item: Item | null) => boolean;
  hide: () => void;
  openTerminal: (of: string) => void;
  /** What a session can do with the terminal. */
  terminal: (of: string) => NonNullable<ItemPageProps["terminal"]>;
  /** What a session can do with the place beside it. */
  side: (of: string) => Side;
  /** Takes the place where a session draws its preview or its files. */
  setSlot: (slot: HTMLElement | null) => void;
}

/** Keeps what stands beside a session. One thing at a time. */
export function useShell(): Shell {
  const [shown, setShown] = useState<Shown>(HIDDEN);
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  const hide = (): void => setShown(HIDDEN);
  const openTerminal = (of: string): void => setShown(({ asked }) => ({ of, server: null, path: null, asked: asked + 1 }));
  return {
    shown,
    isFor: (id, item) =>
      id !== null && shown.of === id && (shown.server === null || (item?.id === id && item.servers?.list.some((server) => server.id === shown.server) === true)),
    hide,
    openTerminal,
    terminal: (of) => ({
      open: shown.of === of && shown.server === null && shown.path === null && !shown.files,
      show: () => openTerminal(of),
      hide,
      watch: (server) => setShown(({ asked }) => ({ of, server, path: null, asked: asked + 1 })),
    }),
    side: (of) => ({
      open: shown.of !== of ? null : shown.files ? "files" : shown.path !== null ? "preview" : null,
      slot,
      path: shown.path ?? "",
      show: (path) => setShown(({ asked }) => ({ of, server: null, path, asked })),
      review: () => setShown(({ asked }) => ({ of, server: null, path: null, files: true, asked })),
      hide,
    }),
    setSlot,
  };
}

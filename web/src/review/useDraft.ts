import { useEffect, useRef, useState } from "react";
import type { Accepted, Remark } from "../api/types";
import type { Selection } from "./selection";

/** What the user prepares before deciding: it is kept while they go from one part of the page to another. */
export interface Draft {
  /** Files left out. */
  out: Selection;
  setOut: (out: Selection) => void;
  /** The commit message as they wrote it, `null` while the proposed one stands. */
  message: string | null;
  setMessage: (message: string | null) => void;
  /** What they say of the lines, not sent yet. */
  remarks: Remark[];
  setRemarks: (remarks: Remark[]) => void;
  /** What came of the last decision, `null` before the first one. */
  done: Accepted | null;
  setDone: (done: Accepted | null) => void;
}

/**
 * Keeps what the user prepares for the files of a conversation, as long as some wait: the next ones start anew. The ones of
 * `lost` are out until the user takes them in.
 */
export function useDraft(waiting: boolean, lost: string[]): Draft {
  const known = useRef(new Set<string>());
  const [out, setOut] = useState<Selection>(new Set());
  const [message, setMessage] = useState<string | null>(null);
  const [remarks, setRemarks] = useState<Remark[]>([]);
  const [done, setDone] = useState<Accepted | null>(null);
  useEffect(() => {
    setOut(new Set());
    setMessage(null);
    setRemarks([]);
    setDone(null);
    known.current = new Set();
  }, [waiting]);
  useEffect(() => {
    const fresh = lost.filter((path) => !known.current.has(path));
    if (fresh.length === 0) return;
    fresh.forEach((path) => known.current.add(path));
    setOut((now) => new Set([...now, ...fresh]));
    // The list is another one at each reading: what it holds is what counts.
  }, [waiting, lost.join("\n")]);
  return { out, setOut, message, setMessage, remarks, setRemarks, done, setDone };
}

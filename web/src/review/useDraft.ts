import { useEffect, useState } from "react";
import type { Accepted } from "../api/types";
import type { Selection } from "./selection";

/** What the user prepares before deciding: it is kept while they go from one part of the page to another. */
export interface Draft {
  /** Files left out. */
  out: Selection;
  setOut: (out: Selection) => void;
  /** The commit message as they wrote it, `null` while the proposed one stands. */
  message: string | null;
  setMessage: (message: string | null) => void;
  /** What came of the last decision, `null` before the first one. */
  done: Accepted | null;
  setDone: (done: Accepted | null) => void;
}

/** Keeps what the user prepares for the files of a conversation, as long as some wait: the next ones start anew. */
export function useDraft(waiting: boolean): Draft {
  const [out, setOut] = useState<Selection>(new Set());
  const [message, setMessage] = useState<string | null>(null);
  const [done, setDone] = useState<Accepted | null>(null);
  useEffect(() => {
    setOut(new Set());
    setMessage(null);
    setDone(null);
  }, [waiting]);
  return { out, setOut, message, setMessage, done, setDone };
}

import { useEffect, useState } from "react";
import type { Selection } from "./selection";

/** What the user prepares before deciding: it is kept while they go from one part of the page to another. */
export interface Draft {
  /** Files left out. */
  out: Selection;
  setOut: (out: Selection) => void;
  /** The commit message as they wrote it, `null` while the proposed one stands. */
  message: string | null;
  setMessage: (message: string | null) => void;
  /** What came of the last decision. */
  said: string;
  setSaid: (said: string) => void;
}

/** Keeps what the user prepares for the files of a conversation, as long as some wait: the next ones start anew. */
export function useDraft(waiting: boolean): Draft {
  const [out, setOut] = useState<Selection>(new Set());
  const [message, setMessage] = useState<string | null>(null);
  const [said, setSaid] = useState("");
  useEffect(() => {
    setOut(new Set());
    setMessage(null);
    setSaid("");
  }, [waiting]);
  return { out, setOut, message, setMessage, said, setSaid };
}

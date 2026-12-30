import { useCallback, useEffect, useState } from "react";

/** How long a copy is said to be done, in milliseconds. */
const SAID_FOR = 1_500;

/** Whether something was just copied, and what tells it. */
export function useCopied(): [boolean, () => void] {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), SAID_FOR);
    return () => clearTimeout(timer);
  }, [copied]);
  return [copied, useCallback(() => setCopied(true), [])];
}

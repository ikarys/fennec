import { useCallback, useState } from "react";
import { reason } from "../ui/text";

/** Things the user asks, and what went wrong with the last one. */
export interface Attempts {
  /** What went wrong last, "" when nothing did. */
  error: string;
  /** Runs something the user asked. A refusal is said, and gives `undefined`. */
  attempt: <T>(action: () => Promise<T>) => Promise<T | undefined>;
  /** Says nothing any more. */
  forget: () => void;
}

/** Runs what the user asks, and keeps what went wrong to say it. */
export function useAttempt(): Attempts {
  const [error, setError] = useState("");
  const forget = useCallback(() => setError(""), []);
  const attempt = useCallback(async <T>(action: () => Promise<T>): Promise<T | undefined> => {
    setError("");
    try {
      return await action();
    } catch (problem) {
      setError(reason(problem));
      return undefined;
    }
  }, []);
  return { error, attempt, forget };
}

import { useCallback, useState } from "react";
import { reason } from "../ui/text";

/** Things the user asks, and what went wrong with the last one. */
export interface Attempts {
  /** What went wrong last, "" when nothing did. */
  error: string;
  /** What the system said of it, "" when the words hold it all. */
  detail: string;
  /** Runs something the user asked. A refusal is said, and gives `undefined`. */
  attempt: <T>(action: () => Promise<T>) => Promise<T | undefined>;
  /** Says nothing any more. */
  forget: () => void;
}

const NOTHING = { error: "", detail: "" };

/** Runs what the user asks, and keeps what went wrong to say it. */
export function useAttempt(): Attempts {
  const [{ error, detail }, setWrong] = useState(NOTHING);
  const forget = useCallback(() => setWrong(NOTHING), []);
  const attempt = useCallback(async <T>(action: () => Promise<T>): Promise<T | undefined> => {
    setWrong(NOTHING);
    try {
      return await action();
    } catch (problem) {
      const cause = problem instanceof Error ? problem.cause : undefined;
      setWrong({ error: reason(problem), detail: typeof cause === "string" ? cause : "" });
      return undefined;
    }
  }, []);
  return { error, detail, attempt, forget };
}

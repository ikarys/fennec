import { useCallback, useEffect, useState } from "react";
import { useAttempt } from "../app/useAttempt";

/** Some settings kept by the server, and what changes them. */
export interface Settings<T> {
  /** `null` until they are read. */
  value: T | null;
  /** What went wrong last, "" when nothing did. */
  error: string;
  /** Makes a change. It answers with the settings it leaves. Gives whether it was accepted. */
  change: (action: () => Promise<T>) => Promise<boolean>;
}

/** Reads settings, and keeps what each change makes of them. */
export function useSettings<T>(read: () => Promise<T>, onChange?: () => void): Settings<T> {
  const [value, setValue] = useState<T | null>(null);
  const { error, attempt } = useAttempt();
  const take = useCallback(
    async (action: () => Promise<T>): Promise<boolean> => {
      const next = await attempt(action);
      if (next !== undefined) setValue(next);
      return next !== undefined;
    },
    [attempt],
  );
  useEffect(() => void take(read), [take, read]);
  return {
    value,
    error,
    change: async (action) => {
      const done = await take(action);
      if (done) onChange?.();
      return done;
    },
  };
}

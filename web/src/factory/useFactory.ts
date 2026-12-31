import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "../api/client";
import type { Look } from "../api/client";
import type { Factory } from "../api/factory-types";
import type { Tree } from "../api/types";
import { useAttempt } from "../app/useAttempt";

/** What the screen of the factory knows, and what it can ask. */
export interface FactoryState {
  /** `null` until it is read. The one before stays while another part is read. */
  factory: Factory | null;
  /** What went wrong last. */
  error: string;
  /** Does something, then shows what it became. Resolves to `undefined` when it was refused. */
  run: <T>(action: () => Promise<T>) => Promise<T | undefined>;
}

/** Reads the factory while it is `shown`. `tree` is read again at each change of the server: so is the factory. */
export function useFactory(shown: boolean, { agent = "", flow = "", task = "", columns = "false", project = "" }: Look, tree: Tree | null): FactoryState {
  const [factory, setFactory] = useState<Factory | null>(null);
  const { error, attempt, forget } = useAttempt();
  const last = useRef<Promise<void>>(undefined);

  /** Resolves once what is shown is at least as new as this call. */
  const read = useCallback((): Promise<void> => {
    const turn: Promise<void> = api.getFactory({ agent, flow, task, columns, project }).then((next) => {
      // An answer that another one overtook is old: the other one is waited for.
      if (last.current !== turn) return last.current;
      setFactory(next);
    });
    last.current = turn;
    return turn;
  }, [agent, flow, task, columns, project]);

  useEffect(() => {
    if (shown && tree !== null) void read().catch(() => undefined);
  }, [shown, tree, read]);
  useEffect(forget, [agent, flow, task, forget]);

  // One at a time: leaving a field keeps it, and what is pressed right after must find it kept.
  const line = useRef<Promise<unknown>>(Promise.resolve());
  const run = <T>(action: () => Promise<T>): Promise<T | undefined> => {
    const turn = line.current.then(() =>
      attempt(async () => {
        const done = await action();
        await read().catch(() => undefined);
        return done;
      }),
    );
    line.current = turn;
    return turn;
  };
  return { factory, error, run };
}

import { useEffect, useState } from "react";
import { getHosts } from "../api/client";
import type { Host } from "../api/types";

/** Who a session that is not started yet will talk to. */
export interface NextHost {
  /** `null` until it is known. */
  host: Host | null;
  /** The one the user chose, `undefined` when they did not. */
  chosen: string | undefined;
  choose: (host: Host) => void;
}

/** A choice is for one session: once it is there, the next one starts with its own agent. */
export function useHost(fresh: boolean): NextHost {
  const [own, setOwn] = useState<Host | null>(null);
  const [chosen, choose] = useState<Host | null>(null);
  useEffect(() => choose(null), [fresh]);
  // Without an answer there is no menu: the session starts with its own agent.
  useEffect(() => void getHosts("").then(({ ready }) => setOwn(ready[0] ?? null), () => undefined), []);
  return { host: chosen ?? own, chosen: chosen?.id, choose };
}

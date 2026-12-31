import { useEffect, useState } from "react";
import * as api from "../api/client";
import type { Pick } from "../api/types";

/** Who will put the files of a session that is not started yet in its folder. */
export interface NextFiling {
  /** Empty when there is nothing to choose. */
  picks: Pick[];
  /** What the user chose, `undefined` when they did not. */
  chosen: string | undefined;
  choose: (filing: string) => void;
}

/** Asks who can. A choice is for one session: it goes with the folder, and once the session is there. */
export function useFiling(folder: string, fresh: boolean): NextFiling {
  const [picks, setPicks] = useState<Pick[]>([]);
  const [chosen, choose] = useState<string>();
  useEffect(() => choose(undefined), [folder, fresh]);
  useEffect(() => {
    // Without a folder, files have nowhere to go.
    setPicks((now) => (folder === "" ? [] : now));
    if (!fresh || folder === "") return;
    let late = false;
    api.getFiling({ folder, group: "", filing: chosen }).then(
      (read) => late || setPicks(read),
      // Sending will say what is wrong with this folder.
      () => late || setPicks([]),
    );
    return () => {
      late = true;
    };
  }, [folder, fresh, chosen]);
  return { picks, chosen, choose };
}

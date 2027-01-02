import { useEffect, useState } from "react";
import { getCommands } from "../api/client";
import type { Here } from "../api/client";

/** The first word, when it starts with a sign. A slash or a hash alone calls nothing. */
const FIRST = /^\s*([/#]\S+|!\S*)/;

/** The first word of a line when it is more than words for the agent, as the server says; "" otherwise. Wherever the caret is. */
export function useCalled(text: string, { id, folder }: Here): string {
  const first = FIRST.exec(text)?.[1] ?? "";
  const [called, setCalled] = useState("");
  useEffect(() => {
    if (first === "") return;
    let late = false;
    const keep = (known: string): void => {
      if (!late) setCalled(known);
    };
    getCommands(first, { id, folder }).then((menu) => keep(menu.called), () => keep(""));
    return () => {
      late = true;
    };
  }, [first, id, folder]);
  // The one before stays until the next one is there: a letter more does not make it blink.
  return first.startsWith(called) ? called : "";
}

import { useState } from "react";

/** Something that is on or off, remembered on this browser only, and what turns it. It is off at first. */
export function useFlag(name: string): [boolean, () => void] {
  const [on, setOn] = useState(() => localStorage.getItem(name) !== null);
  const turn = (): void => {
    if (on) localStorage.removeItem(name);
    else localStorage.setItem(name, "yes");
    setOn(!on);
  };
  return [on, turn];
}

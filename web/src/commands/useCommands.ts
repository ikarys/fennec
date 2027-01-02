import { useEffect, useState } from "react";
import type { KeyboardEvent } from "react";
import { getCommands } from "../api/client";
import type { Here } from "../api/client";
import type { CommandAct, CommandChoice, CommandMenu, ExpectedCommand } from "../api/types";

const NOTHING: CommandMenu = { picks: [], command: null, called: "" };

/** The commands over the line. */
export interface Commands {
  /** What can be picked, nothing when the list is closed. */
  picks: CommandChoice[];
  /** The place of the chosen one. */
  chosen: number;
  /** The command whose name is written in full. */
  command: ExpectedCommand | null;
  /** Chooses the one at this place. */
  point: (place: number) => void;
  pick: (choice: CommandChoice) => void;
  /** Takes the keys of the list. Whether this one was for it. */
  press: (event: KeyboardEvent) => boolean;
}

/** Follows what is being called, "" for nothing: what there is comes from the server, `onPick` does what was picked. */
export function useCommands(typed: string, { id, folder }: Here, onPick: (act: CommandAct) => void): Commands {
  /** What was found, and the words it was found for. */
  const [found, setFound] = useState({ typed: "", menu: NOTHING });
  // A choice and a closed list hold until something else is typed.
  const [chosen, setChosen] = useState({ typed: "", place: 0 });
  const [closed, setClosed] = useState<string | null>(null);
  const calls = typed !== "";
  useEffect(() => {
    let late = false;
    const keep = (menu: CommandMenu): void => {
      if (!late) setFound({ typed, menu });
    };
    if (calls) getCommands(typed, { id, folder }).then(keep, () => keep(NOTHING));
    else keep(NOTHING);
    return () => {
      late = true;
    };
  }, [calls, typed, id, folder]);

  // The one before stays in sight until the next one is there.
  const { picks, command } = calls ? found.menu : NOTHING;
  const open = closed !== typed && picks.length > 0;
  const place = chosen.typed === typed ? Math.min(chosen.place, picks.length - 1) : 0;
  const point = (to: number): void => setChosen({ typed, place: to });
  const pick = (choice: CommandChoice): void => onPick(choice.act);
  /** What a key does in the list, `undefined` when it is not for it. */
  const act = (key: string): (() => void) | undefined => {
    const choice = picks[place];
    if (key === "ArrowDown") return () => point((place + 1) % picks.length);
    if (key === "ArrowUp") return () => point((place + picks.length - 1) % picks.length);
    if (key === "Escape") return () => setClosed(typed);
    // Too soon to know what these words mean: they are sent as they are, and the server says what is wrong.
    if (found.typed !== typed || choice === undefined) return undefined;
    // Written in full, it needs no choice: Enter sends it.
    if (key === "Tab" || (key === "Enter" && (command === null || place > 0))) return () => pick(choice);
    return undefined;
  };
  const press = (event: KeyboardEvent): boolean => {
    if (!open || event.shiftKey || event.ctrlKey || event.altKey || event.metaKey) return false;
    const done = act(event.key);
    if (done === undefined) return false;
    event.preventDefault();
    // Escape closes the list, and does not leave the line.
    event.stopPropagation();
    done();
    return true;
  };
  return { picks: open ? picks : [], chosen: place, command, point, pick, press };
}

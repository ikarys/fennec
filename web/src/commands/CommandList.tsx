import { useEffect, useRef } from "react";
import type { CommandChoice } from "../api/types";
import "./CommandList.css";

/** Props for {@link CommandList}. */
export interface CommandListProps {
  id: string;
  /** Nothing shows without any. */
  picks: CommandChoice[];
  /** The place of the chosen one. */
  chosen: number;
  onPoint: (place: number) => void;
  onPick: (choice: CommandChoice) => void;
}

/** The name of a line of the list, for the field that chooses in it. */
export const optionOf = (list: string, place: number): string => `${list}-${place}`;

/** What can be called, over the line one writes in: the focus stays in the line. */
export function CommandList({ id, picks, chosen, onPoint, onPick }: CommandListProps) {
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => {
    list.current?.children[chosen]?.scrollIntoView({ block: "nearest" });
  }, [chosen, picks]);
  if (picks.length === 0) return null;
  return (
    <ul ref={list} id={id} className="commands" role="listbox" aria-label="Commands">
      {picks.map((choice, place) => (
        <li
          key={`${choice.from} ${choice.before}${choice.word}${choice.after} ${choice.what}`}
          id={optionOf(id, place)}
          role="option"
          aria-selected={place === chosen}
          title={choice.what}
          onMouseMove={() => place !== chosen && onPoint(place)}
          onMouseDown={(event) => {
            // The line keeps the focus.
            event.preventDefault();
            onPick(choice);
          }}
        >
          <span className="commands__name">
            {choice.before}
            {choice.word !== "" && <b>{choice.word}</b>}
            {choice.after}
          </span>
          <span className="commands__what">{choice.what}</span>
          <span className="commands__from">{choice.from}</span>
        </li>
      ))}
    </ul>
  );
}

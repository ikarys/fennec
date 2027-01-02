import { useEffect, useId, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { getTree } from "../api/client";
import type { Entry, Tree } from "../api/types";
import { Dialog } from "../ui/Dialog";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import { StateIcon } from "../ui/StateIcon";
import "./Palette.css";

/** Something to do from anywhere. */
export interface Deed {
  name: string;
  icon: IconName;
  /** The key that does it without the palette. */
  hot?: string;
  run: () => void;
}

/** Props for {@link Palette}. */
export interface PaletteProps {
  deeds: Deed[];
  /** Opens a session, at a message when the words were found there. */
  onOpen: (id: string, at?: number) => void;
  onClose: () => void;
}

/** A line of the list. */
interface Line {
  key: string;
  drawing: ReactNode;
  name: string;
  /** Where the words were found, when its name does not hold them. */
  found?: Entry["found"];
  note: string;
  run: () => void;
}

/** The sessions of a tree: the ones whose name holds the words, then the ones where they were said. */
const inside = (tree: Tree): Entry[] => {
  const stems = tree.projects.flatMap(({ groups, sessions }) => [...sessions, ...groups.flatMap((group) => group.sessions)]);
  const all = stems.flatMap((stem) => [stem, ...stem.under]);
  return [...all.filter(({ found }) => found === null), ...all.filter(({ found }) => found !== null)];
};

/** Goes to a session or a screen by typing a few letters of it. The server finds the sessions, by their messages too. */
export function Palette({ deeds, onOpen, onClose }: PaletteProps) {
  const [find, setFind] = useState("");
  const [sessions, setSessions] = useState<Entry[]>([]);
  const [at, setAt] = useState(0);
  const list = useId();
  const box = useRef<HTMLUListElement>(null);
  const sought = find.trim();
  useEffect(() => {
    let here = true;
    getTree({ find: sought, only: null }).then(
      (tree) => here && setSessions(sought === "" ? [...tree.waiting, ...tree.lately] : inside(tree)),
      // The lost link is already said on the page.
      () => undefined,
    );
    return () => {
      here = false;
    };
  }, [sought]);
  const lines: Line[] = [
    ...deeds
      .filter(({ name }) => name.toLowerCase().includes(sought.toLowerCase()))
      .map(({ name, icon, hot = "", run }) => ({ key: name, drawing: <Icon name={icon} />, name, note: hot, run })),
    ...sessions.map(({ id, title, project, standing: { sign, label }, found }) => ({
      key: id,
      drawing: <StateIcon sign={sign} label={label} />,
      name: title || "Untitled",
      found,
      note: project,
      run: () => onOpen(id, found?.at),
    })),
  ];
  // Fewer lines can come while one further is picked.
  const on = Math.min(at, lines.length - 1);
  useEffect(() => {
    box.current?.children[on]?.scrollIntoView({ block: "nearest" });
  }, [on]);
  const pick = (line: Line | undefined): void => {
    if (line === undefined) return;
    onClose();
    line.run();
  };
  const press = (event: KeyboardEvent): void => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step !== undefined) setAt((on + step + lines.length) % Math.max(1, lines.length));
    else if (event.key === "Enter" && !event.nativeEvent.isComposing) pick(lines[on]);
    else return;
    event.preventDefault();
  };
  return (
    <Dialog title="Go to" onClose={onClose}>
      <input
        type="text"
        className="palette"
        role="combobox"
        aria-label="Go to"
        aria-expanded
        aria-controls={list}
        aria-activedescendant={on < 0 ? undefined : `${list}-${on}`}
        placeholder="A session, a word said in it, a screen"
        autoComplete="off"
        autoFocus
        value={find}
        onChange={(event) => {
          setFind(event.target.value);
          setAt(0);
        }}
        onKeyDown={press}
      />
      <ul ref={box} id={list} className="palette__list" role="listbox" aria-label="Found">
        {lines.map((line, n) => (
          <li key={line.key} id={`${list}-${n}`} role="option" aria-selected={n === on} onPointerMove={() => setAt(n)} onClick={() => pick(line)}>
            {line.drawing}
            <span>
              {line.name}
              {line.found && (
                <em>
                  {line.found.before}
                  <mark>{line.found.word}</mark>
                  {line.found.after}
                </em>
              )}
            </span>
            <small>{line.note}</small>
          </li>
        ))}
      </ul>
      {lines.length === 0 && <p role="status">Nothing found</p>}
    </Dialog>
  );
}

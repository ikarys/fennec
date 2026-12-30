import { useState } from "react";
import type { Head } from "../api/types";
import { NameField } from "../ui/NameField";
import "./GroupPicker.css";

/** Value of the line that makes a new group. No group has it: names have no line break. */
const NEW = "\n";

/** Value of the line of a session to go under. */
const under = (id: string): string => NEW + id;

/** Props for {@link GroupPicker}. */
export interface GroupPickerProps {
  /** The group it is in, "" for none. */
  group: string;
  /** The groups of its project. */
  groups: string[];
  /** The session it is under, "" for none. */
  above: string;
  /** The sessions it can be under. */
  heads: Head[];
  onPick: (group: string) => Promise<unknown>;
  onUnder: (id: string) => Promise<unknown>;
  /** Makes a group and puts the session in it. A refusal is thrown. */
  onNew: (name: string) => Promise<unknown>;
}

/** Where a session is kept: in a group, or under another session. It moves from here too, without the mouse. */
export function GroupPicker({ group, groups, above, heads, onPick, onUnder, onNew }: GroupPickerProps) {
  const [naming, setNaming] = useState(false);
  if (naming) return <NameField label="Group name" onName={onNew} onClose={() => setNaming(false)} />;
  const pick = (value: string): void => {
    if (value === NEW) setNaming(true);
    else void (value.startsWith(NEW) ? onUnder(value.slice(NEW.length)) : onPick(value));
  };
  return (
    <select
      className="group-picker"
      aria-label="Group"
      title="Move it to a group, or under another session"
      value={above === "" ? group : under(above)}
      onChange={({ target }) => pick(target.value)}
    >
      {["", ...groups].map((name) => (
        <option key={name} value={name}>
          {name || "No group"}
        </option>
      ))}
      <option value={NEW}>New group…</option>
      {heads.length > 0 && (
        <optgroup label="Under a session">
          {heads.map(({ id, title }) => (
            <option key={id} value={under(id)}>
              {`Under ${title || "Untitled"}`}
            </option>
          ))}
        </optgroup>
      )}
    </select>
  );
}

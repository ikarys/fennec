import { useState } from "react";
import { NameField } from "../ui/NameField";
import "./GroupPicker.css";

/** Value of the line that makes a new group. No group has it: names have no line break. */
const NEW = "\n";

/** Props for {@link GroupPicker}. */
export interface GroupPickerProps {
  /** The group it is in, "" for none. */
  group: string;
  /** The groups of its project. */
  groups: string[];
  onPick: (group: string) => Promise<unknown>;
  /** Makes a group and puts the session in it. A refusal is thrown. */
  onNew: (name: string) => Promise<unknown>;
}

/** The group a session is kept in. It moves from here too, without the mouse. */
export function GroupPicker({ group, groups, onPick, onNew }: GroupPickerProps) {
  const [naming, setNaming] = useState(false);
  if (naming) return <NameField label="Group name" onName={onNew} onClose={() => setNaming(false)} />;
  return (
    <select
      className="group-picker"
      aria-label="Group"
      title="Move it to another group"
      value={group}
      onChange={({ target: { value } }) => (value === NEW ? setNaming(true) : void onPick(value))}
    >
      {["", ...groups].map((name) => (
        <option key={name} value={name}>
          {name || "No group"}
        </option>
      ))}
      <option value={NEW}>New group…</option>
    </select>
  );
}

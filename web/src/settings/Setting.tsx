import type { ReactNode } from "react";
import "./Setting.css";

/** Props for {@link Setting}. */
export interface SettingProps {
  label: string;
  /** What it does, or why it is as it is. */
  note?: ReactNode;
  /** What changes it. */
  children: ReactNode;
}

/** One line of the settings: its name, what changes it, and a word about it. */
export function Setting({ label, note, children }: SettingProps) {
  return (
    <div className="setting">
      <span>{label}</span>
      <div>
        {children}
        {note !== undefined && <small>{note}</small>}
      </div>
    </div>
  );
}

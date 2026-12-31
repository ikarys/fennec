import type { Part, Tab } from "../api/types";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import "./Tabs.css";

/** How each part is drawn, and the key that opens it. */
const PARTS: Record<Part, { icon: IconName; key: string }> = {
  log: { icon: "talk", key: "l" },
  now: { icon: "done", key: "r" },
  preview: { icon: "groups", key: "p" },
  files: { icon: "files", key: "f" },
  tasks: { icon: "tasks", key: "t" },
  workflow: { icon: "workflow", key: "w" },
};

/** Props for {@link Tabs}. */
export interface TabsProps {
  tabs: Tab[];
  current: Part;
  onPick: (part: Part) => void;
}

/** The parts of a session. A talk has only one: nothing to choose. */
export function Tabs({ tabs, current, onPick }: TabsProps) {
  if (tabs.length < 2) return null;
  return (
    <nav className="tabs" aria-label="Parts of the session">
      {tabs.map(({ part, label, count, calls }) => (
        <button
          key={part}
          type="button"
          data-part={part}
          aria-current={part === current ? "page" : undefined}
          data-hot={PARTS[part].key}
          title={`${label} (${PARTS[part].key.toUpperCase()})`}
          onClick={() => onPick(part)}
        >
          <Icon name={calls ? "hand" : PARTS[part].icon} />
          {label}
          {count !== null && <em>{count}</em>}
        </button>
      ))}
    </nav>
  );
}

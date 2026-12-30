import { Icon } from "./Icon";
import type { IconName } from "./Icon";
import "./Acts.css";

/** Something to do on a line. */
export interface Act {
  icon: IconName;
  /** What it does, in words. */
  label: string;
  onPress: () => void;
  /** Whether it is on, for one that stays so. */
  on?: boolean;
  /** It takes something away. */
  removes?: boolean;
  /** Why it cannot be done now. */
  held?: string;
}

/** Small buttons at the end of a line. */
export function Acts({ acts }: { acts: Act[] }) {
  return acts.map(({ icon, label, onPress, on, removes, held = "" }) => (
    <button
      key={icon}
      type="button"
      className={removes ? "act act--removes" : "act"}
      title={held === "" ? label : `${label}. ${held}`}
      aria-label={label}
      aria-pressed={on}
      disabled={held !== ""}
      onClick={onPress}
    >
      <Icon name={icon} />
    </button>
  ));
}

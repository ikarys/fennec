import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import emblem from "./emblem.png";
import "./Dock.css";

/** A screen of Fennec. */
export type Screen = "sessions" | "factory" | "insight" | "usage" | "settings";

/** How the bar shows a screen. */
interface Entry {
  screen: Screen;
  icon: IconName;
  name: string;
}

/** The screens, in the order of the bar. */
const SCREENS: Entry[] = [
  { screen: "sessions", icon: "sessions", name: "Sessions" },
  { screen: "factory", icon: "factory", name: "Factory" },
  { screen: "insight", icon: "insight", name: "Insight" },
  { screen: "usage", icon: "usage", name: "Machine" },
];

/** The screen that stands alone, at the bottom of the bar. */
const SETTINGS: Entry = { screen: "settings", icon: "settings", name: "Settings" };

/** Props for {@link Dock}. */
export interface DockProps {
  screen: Screen;
  /** What waits for the user on each screen, said while it is out of sight. */
  waiting: Partial<Record<Screen, number>>;
  /** The bar of the sessions is folded. */
  folded: boolean;
  /** A screen was picked. The sessions, picked again, fold or unfold their bar. */
  onPick: (screen: Screen) => void;
  /** Writes a note, over any screen. */
  onNote: () => void;
}

/** The bar on the left: what belongs to all of Fennec. What belongs to a session is in that session. */
export function Dock({ screen: shown, waiting, folded, onPick, onNote }: DockProps) {
  const entry = ({ screen, icon, name }: Entry) => {
    const count = waiting[screen] ?? 0;
    const turns = screen === "sessions" && screen === shown;
    return (
      <button
        key={screen}
        type="button"
        title={turns ? `${folded ? "Show" : "Hide"} the sessions (B)` : name}
        data-hot={turns ? "b" : undefined}
        aria-expanded={turns ? !folded : undefined}
        aria-label={count > 0 ? `${name}, ${count} for you` : name}
        aria-current={screen === shown ? "page" : undefined}
        onClick={() => onPick(screen)}
      >
        <Icon name={turns && folded ? "panelLeftOpen" : icon} />
        {(screen !== shown || (turns && folded)) && count > 0 && <em>{count}</em>}
      </button>
    );
  };

  return (
    <nav className="dock" aria-label="Fennec">
      <img className="dock__emblem" src={emblem} alt="" />
      {SCREENS.map(entry)}
      <hr aria-hidden="true" />
      <button
        type="button"
        title="Quick note (Q, or Alt+Q while writing)"
        aria-label="Quick note"
        aria-keyshortcuts="q Alt+q"
        data-hot="q"
        onClick={onNote}
      >
        <Icon name="note" />
      </button>
      {entry(SETTINGS)}
    </nav>
  );
}

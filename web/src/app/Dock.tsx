import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import emblem from "./emblem.png";
import "./Dock.css";

/** A screen of Fennec. */
export type Screen = "sessions" | "factory" | "usage";

/** The screens, in the order of the bar. */
const SCREENS: { screen: Screen; icon: IconName; name: string }[] = [
  { screen: "sessions", icon: "sessions", name: "Sessions" },
  { screen: "factory", icon: "factory", name: "Factory" },
  { screen: "usage", icon: "usage", name: "Usage" },
];

/** Props for {@link Dock}. */
export interface DockProps {
  screen: Screen;
  /** What waits for the user on each screen, said while it is out of sight. */
  waiting: Partial<Record<Screen, number>>;
  /** The bar of the sessions is folded. */
  folded: boolean;
  /** A screen was picked. The sessions, picked again, fold or unfold their bar. */
  onPick: (screen: Screen) => void;
  onSettings: () => void;
}

/** The bar on the left: what belongs to all of Fennec. What belongs to a session is in that session. */
export function Dock({ screen: shown, waiting, folded, onPick, onSettings }: DockProps) {
  return (
    <nav className="dock" aria-label="Fennec">
      <img className="dock__emblem" src={emblem} alt="" />
      {SCREENS.map(({ screen, icon, name }) => {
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
          <Icon name={icon} />
          {(screen !== shown || (turns && folded)) && count > 0 && <em>{count}</em>}
        </button>
        );
      })}
      <button type="button" className="dock__last" title="Settings" onClick={onSettings}>
        <Icon name="settings" />
      </button>
    </nav>
  );
}

import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import emblem from "./emblem.png";
import "./Dock.css";

/** A screen of Fennec. */
export type Screen = "sessions" | "usage";

/** The screens, in the order of the bar. */
const SCREENS: { screen: Screen; icon: IconName; name: string }[] = [
  { screen: "sessions", icon: "sessions", name: "Sessions" },
  { screen: "usage", icon: "usage", name: "Usage" },
];

/** Props for {@link Dock}. */
export interface DockProps {
  screen: Screen;
  /** Sessions that wait for the user, said while they are out of sight. */
  waiting: number;
  onPick: (screen: Screen) => void;
}

/** The bar on the left: what belongs to all of Fennec. What belongs to a session is in that session. */
export function Dock({ screen: shown, waiting, onPick }: DockProps) {
  return (
    <nav className="dock" aria-label="Fennec">
      <img className="dock__emblem" src={emblem} alt="" />
      {SCREENS.map(({ screen, icon, name }) => (
        <button
          key={screen}
          type="button"
          title={name}
          aria-label={screen === "sessions" && waiting > 0 ? `${name}, ${waiting} for you` : name}
          aria-current={screen === shown ? "page" : undefined}
          onClick={() => onPick(screen)}
        >
          <Icon name={icon} />
          {screen === "sessions" && shown !== "sessions" && waiting > 0 && <em>{waiting}</em>}
        </button>
      ))}
    </nav>
  );
}

import { PATHS } from "./icons";
import "./Icon.css";

/** A drawing of the set. */
export type IconName = keyof typeof PATHS;

/** Props for {@link Icon}. */
export interface IconProps {
  name: IconName;
  /** What it says, when no text beside it does. */
  label?: string;
  /** It turns: something is being done. */
  spins?: boolean;
}

/** A small line drawing, the size and colour of the text around it. */
export function Icon({ name, label, spins = false }: IconProps) {
  return (
    <svg
      className={spins ? "icon icon--spins" : "icon"}
      viewBox="0 0 24 24"
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={!label}
    >
      <path d={PATHS[name]} />
    </svg>
  );
}

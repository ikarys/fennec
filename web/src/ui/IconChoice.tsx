import { Choice } from "./Choice";
import type { ChoiceProps } from "./Choice";
import { Icon } from "./Icon";
import type { IconName } from "./Icon";
import "./IconChoice.css";

/** Props for {@link IconChoice}. */
export interface IconChoiceProps extends ChoiceProps {
  icon: IconName;
  /** It is not on its usual choice, and that matters. */
  lit?: boolean;
}

/** One of several, as a drawing that says on hover what is chosen. */
export function IconChoice({ icon, lit = false, ...choice }: IconChoiceProps) {
  return (
    <span className={lit ? "iconchoice iconchoice--lit" : "iconchoice"} title={choice.picks.find((pick) => pick.on)?.label}>
      <Icon name={icon} />
      <Choice {...choice} />
    </span>
  );
}

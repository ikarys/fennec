import type { Pick } from "../api/types";
import { Choice } from "../ui/Choice";
import { Icon } from "../ui/Icon";
import "./FilingMenu.css";

/** Props for {@link FilingMenu}. */
export interface FilingMenuProps {
  /** The choices. The first one is to be asked. */
  picks: Pick[];
  onPick: (value: string) => Promise<unknown>;
}

/** Who puts the files the agent makes in the folder: a drawing, lit when they go there by themselves. */
export function FilingMenu({ picks, onPick }: FilingMenuProps) {
  const now = picks.find((pick) => pick.on);
  const alone = now !== picks[0];
  return (
    <span className={alone ? "filing filing--alone" : "filing"} title={now?.label}>
      <Icon name={alone ? "folderDown" : "folder"} />
      <Choice label="Who puts the files the agent makes in your folder" picks={picks} onPick={onPick} />
    </span>
  );
}

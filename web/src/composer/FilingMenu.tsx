import type { Pick } from "../api/types";
import { IconChoice } from "../ui/IconChoice";

/** Props for {@link FilingMenu}. */
export interface FilingMenuProps {
  /** The choices. The first one is to be asked. */
  picks: Pick[];
  onPick: (value: string) => Promise<unknown>;
}

/** Who puts the files the agent makes in the folder: a ticked file, lit when they go there by themselves. */
export function FilingMenu({ picks, onPick }: FilingMenuProps) {
  const alone = picks.find((pick) => pick.on) !== picks[0];
  return (
    <IconChoice
      icon="fileCheck"
      lit={alone}
      label="Who puts the files the agent makes in your folder"
      picks={picks}
      onPick={onPick}
    />
  );
}

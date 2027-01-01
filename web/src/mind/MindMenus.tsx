import type { Brain, MindChange } from "../api/types";
import { Choice } from "../ui/Choice";
import { FlairIcon } from "../ui/Flair";
import "./MindMenus.css";

/** Props for {@link MindMenus}. */
export interface MindMenusProps {
  brain: Brain;
  onChange: (change: MindChange) => Promise<unknown>;
}

/** Who answers: the provider, its model, and how long it thinks. */
export function MindMenus({ brain: { agents, models, efforts }, onChange }: MindMenusProps) {
  return (
    <span className="mind">
      <FlairIcon hue="violet" name="model" />
      {agents.length > 0 && <Choice label="Provider" picks={agents} onPick={(model) => onChange({ model })} />}
      {models.length > 0 && <Choice label="Model" picks={models} onPick={(model) => onChange({ model })} />}
      {efforts.length > 0 && <Choice label="Effort: how long it thinks" picks={efforts} onPick={(effort) => onChange({ effort })} />}
    </span>
  );
}

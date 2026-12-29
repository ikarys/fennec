import type { Item, ModelStatus } from "../api/types";
import { kilo } from "../ui/text";

/** Props for {@link ModelLine}. */
export interface ModelLineProps {
  model: ModelStatus | null;
  /** Tokens of the open conversation. */
  usage: Item["usage"];
}

/** Share of its memory, in percent, from which a model starts to forget. */
const FULL = 80;

/** The model that answers, and what the open conversation costs it. */
export function ModelLine({ model, usage }: ModelLineProps) {
  if (model === null) return "Profile";
  if (!model.reachable) return <span className="keys__lost">Model unreachable</span>;
  // A server with one model answers whatever the name.
  const name = model.served.includes(model.model) ? model.model : (model.served[0] ?? model.model);
  if (usage === null) return name;
  const share = Math.round((100 * usage.context) / model.context);
  return (
    <>
      {name} · <span className={share >= FULL ? "keys__full" : undefined}>ctx {share}%</span> · {kilo(usage.input)} in ·{" "}
      {kilo(usage.output)} out
    </>
  );
}

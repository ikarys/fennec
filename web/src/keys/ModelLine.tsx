import type { Item, ModelStatus } from "../api/types";
import { kilo } from "../ui/text";
import "./ModelLine.css";

/** Props for {@link ModelLine}. */
export interface ModelLineProps {
  model: ModelStatus | null;
  /** Tokens of the open conversation. */
  usage: Item["usage"];
  /** Fennec answers. */
  online: boolean;
  /** Shows what Fennec costs. */
  onUsage: () => void;
}

/** Share of its memory, in percent, from which a model starts to forget. */
const FULL = 80;

/** The model that answers, and what the open conversation costs it. */
export function ModelLine({ model, usage, online, onUsage }: ModelLineProps) {
  if (!online) return <span className="model model__lost">Fennec is not running</span>;
  if (model === null) return <span className="model">Looking for the model</span>;
  if (!model.reachable) return <span className="model model__lost">Model unreachable</span>;
  // A server with one model answers whatever the name.
  const name = model.served.includes(model.model) ? model.model : (model.served[0] ?? model.model);
  const share = usage && Math.round((100 * usage.context) / model.context);
  return (
    <button type="button" className="model" title="CPU, memory, GPU and time spent" onClick={onUsage}>
      <i className="model__live" />
      {name}
      {usage !== null && share !== null && (
        <>
          {" · "}
          <span className={share >= FULL ? "model__full" : undefined}>ctx {share}%</span> · {kilo(usage.input)} in ·{" "}
          {kilo(usage.output)} out
        </>
      )}
    </button>
  );
}

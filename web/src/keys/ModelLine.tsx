import type { ModelStatus } from "../api/types";
import "./ModelLine.css";

/** Props for {@link ModelLine}. */
export interface ModelLineProps {
  model: ModelStatus | null;
  /** Fennec answers. */
  online: boolean;
  /** Shows what Fennec costs. */
  onUsage: () => void;
}

/** The model that answers. */
export function ModelLine({ model, online, onUsage }: ModelLineProps) {
  if (!online) return <span className="model model__lost">Fennec is not running</span>;
  if (model === null) return <span className="model">Looking for the model</span>;
  if (!model.reachable) return <span className="model model__lost">Model unreachable</span>;
  // A server with one model answers whatever the name.
  const name = model.served.includes(model.model) ? model.model : (model.served[0] ?? model.model);
  return (
    <button type="button" className="model" title="CPU, memory, GPU and time spent" onClick={onUsage}>
      <i className="model__live" />
      {name}
    </button>
  );
}

import type { Item, ModelStatus } from "../api/types";
import { kilo } from "../ui/text";

/** Props for {@link Tokens}. */
export interface TokensProps {
  usage: NonNullable<Item["usage"]>;
  /** `null` when it does not answer. */
  model: ModelStatus | null;
}

/** What a conversation costs the model. */
export function Tokens({ usage, model }: TokensProps) {
  const share = model === null ? 0 : Math.round((100 * usage.context) / model.context);
  return (
    <span title="Memory of the model in use, tokens read, tokens written">
      {share > 0 && <span className={model !== null && usage.context >= model.tight ? "tone--needs" : undefined}>ctx {share}% · </span>}
      {kilo(usage.input)} in · {kilo(usage.output)} out
    </span>
  );
}

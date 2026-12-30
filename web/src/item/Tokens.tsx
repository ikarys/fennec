import type { Item, ModelStatus } from "../api/types";
import { kilo } from "../ui/text";

/** Props for {@link Tokens}. */
export interface TokensProps {
  usage: NonNullable<Item["usage"]>;
  /** `null` when it does not answer. */
  model: ModelStatus | null;
}

/** What a conversation costs the model. Without the size of its memory, no share of it is made up. */
export function Tokens({ usage, model }: TokensProps) {
  const { context = null, tight = null } = model ?? {};
  const held = context === null ? kilo(usage.context) : `${Math.round((100 * usage.context) / context)}%`;
  const memory = context === null ? "Tokens in the conversation (the model server does not say how many it can hold)" : `Memory of the model in use, out of ${kilo(context)} tokens`;
  return (
    <span title={`${memory}, tokens read, tokens written`}>
      {usage.context > 0 && <span className={tight !== null && usage.context >= tight ? "tone--needs" : undefined}>ctx {held} · </span>}
      {kilo(usage.input)} in · {kilo(usage.output)} out
    </span>
  );
}

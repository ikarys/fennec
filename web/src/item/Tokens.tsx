import type { Item } from "../api/types";
import { kilo } from "../ui/text";

/** Props for {@link Tokens}. */
export interface TokensProps {
  usage: NonNullable<Item["usage"]>;
  /** What the model can hold, 0 when it is not known. */
  context: number;
}

/** Share of its memory, in percent, from which a model starts to forget. */
const FULL = 80;

/** What a conversation costs the model. */
export function Tokens({ usage, context }: TokensProps) {
  const share = context > 0 ? Math.round((100 * usage.context) / context) : 0;
  return (
    <span title="Memory of the model in use, tokens read, tokens written">
      {share > 0 && <span className={share >= FULL ? "tone--needs" : undefined}>ctx {share}% · </span>}
      {kilo(usage.input)} in · {kilo(usage.output)} out
    </span>
  );
}

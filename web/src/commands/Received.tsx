import type { Piece } from "../api/types";
import { Fold } from "../ui/Fold";
import "./prompt.css";

/** Props for {@link Received}. */
export interface ReceivedProps {
  prompt: Piece[];
}

/** What the model got when a command was called, the words of the user marked. */
export function Received({ prompt }: ReceivedProps) {
  return (
    <Fold summary="What the model received">
      <pre className="prompt">{prompt.map(({ text, typed }, place) => (typed ? <mark key={place}>{text}</mark> : text))}</pre>
    </Fold>
  );
}

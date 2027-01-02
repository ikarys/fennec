import type { Ran } from "../api/types";
import { Icon } from "../ui/Icon";
import "./RanCommand.css";

/** Props for {@link RanCommand}. */
export interface RanCommandProps {
  command: string;
  ran: Ran;
  /** The classes of its block. */
  look: string;
}

/** A command the user ran on their machine, and what it printed. */
export function RanCommand({ command, ran: { output, place, end, failed }, look }: RanCommandProps) {
  return (
    <div className={look}>
      <p className="ran__line">
        <span className="ran__sign">!</span>
        <code>{command}</code>
        {end !== "" && (
          <span className={failed ? "ran__end ran__end--failed" : "ran__end"}>
            {failed && <Icon name="alert" />}
            {end}
          </span>
        )}
      </p>
      {output !== "" && (
        // Long ones scroll in place: the keys must reach it.
        <pre tabIndex={0} aria-label="What it printed">
          {output}
        </pre>
      )}
      <p className="ran__place">{place}</p>
    </div>
  );
}

import type { Count } from "../api/types";
import "./SpentParts.css";

/** What a count is made of: the colour of each part, its name and how much. */
export function SpentParts({ parts }: Pick<Count, "parts">) {
  return (
    <dl className="parts">
      {parts.map(({ kind, name, amount }) => (
        <div key={kind}>
          <dt className="kind" data-kind={kind}>
            {name}
          </dt>
          <dd>{amount}</dd>
        </div>
      ))}
    </dl>
  );
}

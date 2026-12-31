import type { Turn } from "../api/factory-types";
import { WorkFold } from "../steps/WorkFold";
import { Icon } from "../ui/Icon";
import { took } from "../ui/text";
import { Portrait } from "./Portrait";
import "./Trail.css";

/** What each one did with a work, the first first. */
export function Trail({ turns }: { turns: Turn[] }) {
  if (turns.length === 0) return <p className="trail__none">Nobody has finished their part yet.</p>;
  return (
    <ol className="trail">
      {turns.map(({ face, about, ok, back, note, took: spent, work }, at) => (
        <li key={at} className={ok ? undefined : "trail__refused"}>
          <Portrait face={face} />
          <b title={face.role}>{face.name}</b>
          <span>
            {about !== "" && <em>{about}: </em>}
            {!ok && (
              <strong>
                <Icon name="back" />
                Sent back{back !== "" && ` to ${back}`}:{" "}
              </strong>
            )}
            {note}
          </span>
          <small>{took(1, 1 + spent)}</small>
          {work !== null && <WorkFold work={work} />}
        </li>
      ))}
    </ol>
  );
}

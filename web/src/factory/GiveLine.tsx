import { useId, useRef, useState } from "react";
import type { Give } from "../api/factory-types";
import { Line } from "../composer/Line";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import "../composer/Composer.css";
import "./GiveLine.css";

/** Props for {@link GiveLine}. */
export interface GiveLineProps {
  give: Give;
  /** What went wrong last, "" when nothing did. */
  error: string;
  /** Gives the work; resolves to `undefined` when it was refused. */
  onGive: (to: string, project: string, text: string) => Promise<unknown>;
}

/** The line that gives work: what to do, who does it, and where. */
export function GiveLine({ give: { hint, closed, to, projects }, error, onGive }: GiveLineProps) {
  const id = useId();
  const [text, setText] = useState("");
  const [picked, setPicked] = useState<{ to?: string; project?: string }>({});
  const giving = useRef(false);
  // What was picked holds as long as it is offered; else the first one.
  const who = (to.find((one) => one.id === picked.to) ?? to[0])?.id ?? "";
  const where = (projects.find((one) => one.key === picked.project) ?? projects[0])?.key ?? "";
  const send = async (): Promise<void> => {
    const said = text.trim();
    const folder = projects.find((one) => one.key === where)?.folder ?? "";
    if (said === "" || giving.current) return;
    giving.current = true;
    const given = await onGive(who, folder, said);
    giving.current = false;
    if (given !== undefined) setText((now) => (now.trim() === said ? "" : now));
  };
  const group = (flow: boolean, label: string) => {
    const some = to.filter((one) => one.flow === flow);
    return (
      some.length > 0 && (
        <optgroup label={label}>
          {some.map((one) => (
            <option key={one.id} value={one.id}>
              {one.label}
            </option>
          ))}
        </optgroup>
      )
    );
  };
  return (
    <div className="composer">
      {error !== "" && (
        <p className="composer__error" role="alert">
          {error}
        </p>
      )}
      {closed !== "" ? (
        <p className="composer__leave">{closed}</p>
      ) : (
        <div className="composer__box">
          <Line id={id} label={hint} placeholder={hint} text={text} onText={setText} onSend={() => void send()} />
          <div className="composer__bar">
            <span className="give">
              <select aria-label="Who does it" value={who} onChange={(event) => setPicked({ ...picked, to: event.target.value })}>
                {group(false, "Team")}
                {group(true, "Workflows")}
              </select>
              in
              <select aria-label="Project" value={where} onChange={(event) => setPicked({ ...picked, project: event.target.value })}>
                {projects.map(({ key, label }) => (
                  <option key={key} value={key}>
                    {label}
                  </option>
                ))}
              </select>
            </span>
            <Button kind="primary" title="Enter gives it, Shift+Enter starts a line" onPress={send}>
              <Icon name="send" />
              Give
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}

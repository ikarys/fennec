import { useId, useRef, useState } from "react";
import type { Give, Target } from "../api/factory-types";
import { Line } from "../composer/Line";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import "../composer/Composer.css";
import "./GiveLine.css";

/** Props for {@link GiveLine}. */
export interface GiveLineProps {
  give: Give;
  /** What the line is for, written above it. Without it, only its hint says so. */
  title?: string;
  /** What went wrong last, "" when nothing did. */
  error: string;
  /** Gives the work; resolves to `undefined` when it was refused. */
  onGive: (to: string, project: string, text: string) => Promise<unknown>;
}

/** Props for {@link GiveOptions}. */
export interface GiveOptionsProps {
  to: Target[];
}

/** Who can take it: nobody yet and a session alone first, then the team and the workflows. */
export function GiveOptions({ to }: GiveOptionsProps) {
  const alone = to.filter((one) => one.kind === "later" || one.kind === "session");
  const group = (kind: Target["kind"], label: string) => {
    const some = to.filter((one) => one.kind === kind);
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
    <>
      {alone.map((one) => (
        <option key={one.id} value={one.id}>
          {one.label}
        </option>
      ))}
      {group("agent", "Team")}
      {group("flow", "Workflows")}
    </>
  );
}

/** The line that gives work: what to do, who does it, and where. */
export function GiveLine({ give: { hint, closed, to, projects }, title, error, onGive }: GiveLineProps) {
  const id = useId();
  const [text, setText] = useState("");
  const [picked, setPicked] = useState<{ to?: string; project?: string }>({});
  const giving = useRef(false);
  // What was picked holds as long as it is offered; else the first one.
  const taker = to.find((one) => one.id === picked.to) ?? to[0];
  const who = taker?.id ?? "";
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
  return (
    <div className="composer">
      {title !== undefined && (
        <label className="give__title" htmlFor={id}>
          {title}
        </label>
      )}
      {error !== "" && (
        <p className="composer__error" role="alert">
          {error}
        </p>
      )}
      {closed !== "" ? (
        <p className="composer__leave">{closed}</p>
      ) : (
        <>
          <div className="composer__box">
            <Line id={id} label={title ?? hint} placeholder={hint} text={text} onText={setText} onSend={() => void send()} />
            <div className="composer__bar">
              <span className="give">
                <label>
                  Project
                  <select value={where} onChange={(event) => setPicked({ ...picked, project: event.target.value })}>
                    {projects.map(({ key, label }) => (
                      <option key={key} value={key}>
                        {label}
                      </option>
                    ))}
                  </select>
                </label>
                <label>
                  Who does it
                  <select value={who} onChange={(event) => setPicked({ ...picked, to: event.target.value })}>
                    <GiveOptions to={to} />
                  </select>
                </label>
              </span>
              <Button kind="primary" title="Enter does it too, Shift+Enter starts a line" onPress={send}>
                <Icon name={taker?.kind === "later" ? "plus" : "send"} />
                {taker?.act}
              </Button>
            </div>
          </div>
          <p className="give__then" aria-live="polite">
            {taker?.then}
          </p>
        </>
      )}
    </div>
  );
}

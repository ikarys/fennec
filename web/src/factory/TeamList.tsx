import type { ReactNode } from "react";
import type { Factory } from "../api/factory-types";
import type { Tone } from "../api/types";
import type { Looked } from "../app/useAddress";
import { Grip } from "../tree/Grip";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Portrait } from "./Portrait";
import "./TeamList.css";

/** Props for {@link TeamList}. */
export interface TeamListProps {
  factory: Factory;
  /** What is looked at. */
  current: string;
  onLook: (what: Looked) => void;
  onHire: () => Promise<unknown>;
  onDraw: () => Promise<unknown>;
  /** What stays at the bottom. */
  foot: ReactNode;
}

/** Who is there, and which ways a work can go. */
export function TeamList({ factory, current, onLook, onHire, onDraw, foot }: TeamListProps) {
  const { you, agents, flows } = factory;
  const line = (what: Looked, tone: Tone, drawing: ReactNode, name: ReactNode, label: string, more = "") => (
    <button
      type="button"
      className={`mate mate--${tone}${more}`}
      aria-current={current === what ? "page" : undefined}
      onClick={() => onLook(what)}
    >
      {drawing}
      <span className="mate__name">{name}</span>
      <small>{label}</small>
    </button>
  );
  return (
    <aside className="side team" aria-label="Factory">
      <nav className="team__list" aria-label="Team and workflows">
        {line("", you > 0 ? "needs" : "calm", <Icon name="factory" />, "All the work", you > 0 ? `${you} for you` : "")}
        <h3 className="team__head">
          Team
          <Button kind="icon" title="New agent" onPress={onHire}>
            <Icon name="plus" />
          </Button>
        </h3>
        <ul>
          {agents.map(({ face, tone, paused, label }) => (
            <li key={face.id}>
              {line(
                `agent/${face.id}`,
                tone,
                <Portrait face={face} size="middle" />,
                <>
                  <b>{face.name}</b>
                  <i>{face.role}</i>
                </>,
                label,
                paused ? " mate--two mate--paused" : " mate--two",
              )}
            </li>
          ))}
        </ul>
        <h3 className="team__head">
          Workflows
          <Button kind="icon" title="New workflow" onPress={onDraw}>
            <Icon name="plus" />
          </Button>
        </h3>
        <ul>
          {flows.map(({ id, name, tone, label }) => (
            <li key={id}>{line(`flow/${id}`, tone, <Icon name="workflow" />, name, label)}</li>
          ))}
        </ul>
      </nav>
      <div className="side__foot">{foot}</div>
      <Grip />
    </aside>
  );
}

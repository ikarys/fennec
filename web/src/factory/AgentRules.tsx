import { useState } from "react";
import type { ReactNode } from "react";
import type { AgentChange, AgentSheet } from "../api/factory-types";
import type { Pick } from "../api/types";
import type { Looked } from "../app/useAddress";
import { Choice } from "../ui/Choice";
import { Field } from "../ui/Field";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import { Portrait } from "./Portrait";
import "./AgentRules.css";

/** Props for {@link AgentRules}. */
export interface AgentRulesProps {
  agent: AgentSheet;
  onChange: (change: AgentChange) => Promise<unknown>;
  onLook: (what: Looked) => void;
}

/** What an agent is: one line per rule, each changed in place. */
export function AgentRules({ agent, onChange, onLook }: AgentRulesProps) {
  const chosen = agent.folders.filter((folder) => folder.on).map((folder) => folder.value);
  return (
    <>
      <dl className="rules">
        <Rule icon="agent" name="Role">
          <Field label="Role" value={agent.role} placeholder="What it is on the team" onSave={(role) => onChange({ role })} />
        </Rule>
        <Rule icon="edit" name="Mission">
          <Field long label="Mission" value={agent.mission} placeholder="What it must do, each time" onSave={(mission) => onChange({ mission })} />
        </Rule>
        <Rule icon="lock" name="May">
          <Ticks picks={agent.rights} onTick={(right, on) => onChange({ [right]: on })} />
        </Rule>
        {agent.brain.agents.length > 0 && (
          <Rule icon="agent" name="Works with">
            <Choice label="Works with" picks={agent.brain.agents} onPick={(model) => onChange({ model })} />
          </Rule>
        )}
        {agent.brain.models.length > 0 && (
          <Rule icon="model" name="Model">
            <Choice label="Model" picks={agent.brain.models} onPick={(model) => onChange({ model })} />
            {agent.brain.note !== "" && <span className="rules__none">{agent.brain.note}</span>}
          </Rule>
        )}
        {agent.brain.efforts.length > 0 && (
          <Rule icon="usage" name="Effort">
            <Choice label="Effort" picks={agent.brain.efforts} onPick={(effort) => onChange({ effort })} />
          </Rule>
        )}
        <Rule icon="picture" name="Portrait">
          <span className="rules__faces">
            {agent.faces.map((face) => (
              <button
                key={face}
                type="button"
                aria-label={face.replaceAll("-", " ")}
                aria-pressed={face === agent.face}
                onClick={() => void onChange({ face })}
              >
                <Portrait face={{ face, hue: agent.hue }} />
              </button>
            ))}
          </span>
        </Rule>
      </dl>
      <h3 className="rules__alone">
        When it works without you <small>on a task, in a workflow or by itself. Not used when you talk to it in a session.</small>
      </h3>
      <dl className="rules">
        <Rule icon="proof" name="Done when">
          <Field long label="Done when" value={agent.done} placeholder="What shows that it is done, without you" onSave={(done) => onChange({ done })} />
        </Rule>
        <Rule icon="commit" name="Proof command">
          <Field label="Proof command" value={agent.check} placeholder="Optional: a command that fails when it is not done" onSave={(check) => onChange({ check })} />
        </Rule>
        <Rule icon="clock" name="Starts">
          <Choice label="Starts" picks={agent.wakes} onPick={(wake) => onChange({ wake })} />
        </Rule>
        <Rule icon="folder" name="Projects">
          {agent.folders.length === 0 && <span className="rules__none">Projects appear here once you have worked in them.</span>}
          <Ticks
            picks={agent.folders}
            onTick={(folder, on) => onChange({ projects: on ? [...chosen, folder] : chosen.filter((one) => one !== folder) })}
          />
        </Rule>
        <Rule icon="lock" name="May also">
          <Ticks picks={agent.alone} onTick={(right, on) => onChange({ [right]: on })} />
        </Rule>
        <Rule icon="timer" name="Time limit">
          <Choice label="Time limit" picks={agent.limits} onPick={(limit) => onChange({ limit: Number(limit) })} />
        </Rule>
        {agent.flows.length > 0 && (
          <Rule icon="workflow" name="Takes part in">
            {agent.flows.map(({ value, label }) => (
              <button key={value} type="button" className="rules__link" onClick={() => onLook(`flow/${value}`)}>
                {label}
              </button>
            ))}
          </Rule>
        )}
      </dl>
    </>
  );
}

/** One rule: what it is about, and what it says. */
function Rule({ icon, name, children }: { icon: IconName; name: string; children: ReactNode }) {
  return (
    <div className="rules__one">
      <dt>
        <Icon name={icon} />
        {name}
      </dt>
      <dd>{children}</dd>
    </div>
  );
}

/** Any of several, one at a time: the next one starts from what this one gave. */
function Ticks({ picks, onTick }: { picks: Pick[]; onTick: (value: string, on: boolean) => Promise<unknown> }) {
  const [saving, setSaving] = useState(false);
  const tick = async (value: string, on: boolean): Promise<void> => {
    setSaving(true);
    await onTick(value, on);
    setSaving(false);
  };
  return picks.map(({ value, label, on, off_limits: closed }) => (
    <label key={value} className="rules__tick">
      <input type="checkbox" checked={on} disabled={closed || saving} onChange={() => void tick(value, !on)} />
      {label}
    </label>
  ));
}

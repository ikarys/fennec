import { useState } from "react";
import * as api from "../api/settings";
import type { SkillGroup } from "../api/settings-types";
import { Markdown } from "../ui/Markdown";
import { Tick, Ticks } from "./Ticks";
import { useSettings } from "./useSettings";
import "./SkillsSection.css";

/** The skills there are: what each one does and says, and whether the agent is told of it. */
export function SkillsSection() {
  const { value, error, change } = useSettings(api.getSkills);
  if (value === null) return <p>{error || "Reading the skills"}</p>;
  return (
    <section aria-label="Skills">
      <p>
        The agent is told the name and the description of each one, and reads the rest when a task matches. One that is off can still be called
        with /name.
      </p>
      {error !== "" && (
        <p role="alert" className="tone--bad">
          {error}
        </p>
      )}
      {value.length === 0 && <p>None yet. A skill is a folder with a SKILL.md, in ~/.claude/skills or in .claude/skills of a project.</p>}
      {value.map((group) => (
        <Group key={group.project} group={group} onTell={(name, on) => change(() => api.tellSkill(name, on))} />
      ))}
    </section>
  );
}

/** Tells the agent of a skill, or no more. */
type Tell = (name: string, on: boolean) => Promise<unknown>;

/** The skills of one place. */
function Group({ group: { project, label, note, skills }, onTell }: { group: SkillGroup; onTell: Tell }) {
  return (
    <>
      <h2 className="skills__place">
        {label} <small>{note}</small>
      </h2>
      <Ticks>
        {skills.map((skill) => (
          <Skill key={skill.name} project={project} skill={skill} onTell={onTell} />
        ))}
      </Ticks>
    </>
  );
}

/** One skill, which opens on what it says. */
function Skill({ project, skill, onTell }: { project: string; skill: SkillGroup["skills"][number]; onTell: Tell }) {
  const { name, what, path, on } = skill;
  const [text, setText] = useState<string | null>(null);
  const read = (): void => {
    if (text === null) api.readSkill(project, name).then(setText, (problem: Error) => setText(problem.message));
  };
  return (
    <Tick name={name} what={what} on={on} label={`Tell the agent of ${name}`} onTick={() => void onTell(name, !on)} onOpen={read}>
      <code>{path}</code>
      {text !== null && <Markdown text={text} />}
    </Tick>
  );
}

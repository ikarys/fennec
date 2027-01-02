import { useCallback, useState } from "react";
import * as api from "../api/settings";
import type { SkillLine } from "../api/settings-types";
import { Button } from "../ui/Button";
import { Markdown } from "../ui/Markdown";
import { Tick, Ticks } from "./Ticks";
import { useSettings } from "./useSettings";
import "./SkillsSection.css";

/** The skills there are, in all the projects or in one: what each one does and says, and whether the agent is told of it. */
export function SkillsSection() {
  const [project, setProject] = useState("");
  const [sought, setSought] = useState("");
  const read = useCallback(() => api.getSkills(project), [project]);
  const { value, error, change } = useSettings(read);
  if (value === null) return <p>{error || "Reading the skills"}</p>;
  const { places, group } = value;
  const found = group.skills.filter((skill) => matches(skill, sought));
  const tell = (names: string[], on: boolean) => change(() => api.tellSkills(project, names, on));
  const all = (on: boolean) => tell(found.map(({ name }) => name), on);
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
      <div className="skills__bar">
        <select aria-label="Where" value={project} onChange={(event) => setProject(event.target.value)}>
          {places.map((place) => (
            <option key={place.project} value={place.project}>
              {place.label}
            </option>
          ))}
        </select>
        <input
          type="search"
          className="field"
          aria-label="Find a skill"
          placeholder="Find a skill"
          value={sought}
          onChange={(event) => setSought(event.target.value)}
        />
        <Button kind="quiet" disabled={found.every(({ on }) => on)} onPress={() => all(true)}>
          All on
        </Button>
        <Button kind="quiet" disabled={found.every(({ on }) => !on)} onPress={() => all(false)}>
          All off
        </Button>
      </div>
      {group.skills.length === 0 ? (
        <p>None yet. A skill is a folder with a SKILL.md, in ~/.claude/skills or in .claude/skills of a project.</p>
      ) : (
        <p>{group.note}</p>
      )}
      {group.skills.length > 0 && found.length === 0 && <p>No skill says this.</p>}
      <Ticks>
        {found.map((skill) => (
          <Skill key={`${project} ${skill.name}`} project={project} skill={skill} onTell={(on) => void tell([skill.name], on)} />
        ))}
      </Ticks>
    </section>
  );
}

const matches = ({ name, what }: SkillLine, sought: string): boolean => `${name} ${what}`.toLowerCase().includes(sought.trim().toLowerCase());

/** Props for {@link Skill}. */
interface SkillProps {
  project: string;
  skill: SkillLine;
  onTell: (on: boolean) => void;
}

/** One skill, which opens on what it says. */
function Skill({ project, skill: { name, what, path, on, except }, onTell }: SkillProps) {
  const [text, setText] = useState<string | null>(null);
  const read = (): void => {
    if (text === null) api.readSkill(project, name).then(setText, (problem: Error) => setText(problem.message));
  };
  return (
    <Tick
      name={name}
      what={what}
      on={on}
      label={`Tell the agent of ${name}`}
      onTick={() => onTell(!on)}
      onOpen={read}
      aside={except !== "" && <small className="skills__except">{except}</small>}
    >
      <code>{path}</code>
      {text !== null && <Markdown text={text} />}
    </Tick>
  );
}

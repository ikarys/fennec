import type { Project } from "../api/types";
import "./ProjectTabs.css";

/** Props for {@link ProjectTabs}. */
export interface ProjectTabsProps {
  projects: Project[];
  /** Key of the shown project, `null` for all. */
  current: string | null;
  onPick: (key: string | null) => void;
}

/** The projects, and how many of their conversations wait for the user. */
export function ProjectTabs({ projects, current, onPick }: ProjectTabsProps) {
  const tab = (key: string | null, label: string, needs: number) => (
    <button key={key ?? ""} type="button" className="tab" aria-pressed={current === key} onClick={() => onPick(key)}>
      {label}
      {needs > 0 && <span className="tab__count">{needs}</span>}
    </button>
  );
  return (
    <nav className="tabs" aria-label="Projects">
      {tab(null, "All", 0)}
      {projects.map((project) => tab(project.key, project.label, project.needs))}
    </nav>
  );
}

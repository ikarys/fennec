import { useState } from "react";
import { isBack } from "../api/login";
import { LooksSection } from "./LooksSection";
import type { LooksSectionProps } from "./LooksSection";
import { McpSection } from "./McpSection";
import { ModelsSection } from "./ModelsSection";
import type { ModelsSectionProps } from "./ModelsSection";
import { SkillsSection } from "./SkillsSection";
import "./SettingsScreen.css";

const SECTIONS = ["Looks", "Models", "Skills", "MCP"] as const;

/** What can be set, all of Fennec over, one section at a time. */
export function SettingsScreen({ onChange, ...looks }: LooksSectionProps & ModelsSectionProps) {
  const [shown, show] = useState<(typeof SECTIONS)[number]>(isBack() ? "MCP" : "Looks");
  return (
    <main className="settings">
      <h1>Settings</h1>
      <nav aria-label="Sections">
        {SECTIONS.map((section) => (
          <button key={section} type="button" aria-current={section === shown ? "page" : undefined} onClick={() => show(section)}>
            {section}
          </button>
        ))}
      </nav>
      {shown === "Looks" && <LooksSection {...looks} />}
      {shown === "Models" && <ModelsSection onChange={onChange} />}
      {shown === "Skills" && <SkillsSection />}
      {shown === "MCP" && <McpSection />}
    </main>
  );
}

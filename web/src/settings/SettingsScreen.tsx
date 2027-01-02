import { openScreen, useScreenAddress } from "../app/useAddress";
import { AgentsSection } from "./AgentsSection";
import { LooksSection } from "./LooksSection";
import type { LooksSectionProps } from "./LooksSection";
import { McpSection } from "./McpSection";
import { MemorySection } from "./MemorySection";
import { ModelsSection } from "./ModelsSection";
import type { ModelsSectionProps } from "./ModelsSection";
import { SessionsSection } from "./SessionsSection";
import type { SessionsSectionProps } from "./SessionsSection";
import { SkillsSection } from "./SkillsSection";
import "./SettingsScreen.css";

const SECTIONS = ["Looks", "Agents", "Models", "Skills", "MCP", "Memory", "Sessions"] as const;

/** What can be set, all of Fennec over, one section at a time. */
export function SettingsScreen({ onChange, onOpen, onRemoved, ...looks }: LooksSectionProps & ModelsSectionProps & SessionsSectionProps) {
  const asked = useScreenAddress()?.section;
  const shown = SECTIONS.find((section) => section.toLowerCase() === asked) ?? "Looks";
  return (
    <main className="settings">
      <h1>Settings</h1>
      <nav aria-label="Sections">
        {SECTIONS.map((section) => (
          <button key={section} type="button" aria-current={section === shown ? "page" : undefined} onClick={() => openScreen("settings", section.toLowerCase())}>
            {section}
          </button>
        ))}
      </nav>
      {shown === "Looks" && <LooksSection {...looks} />}
      {shown === "Agents" && <AgentsSection onChange={onChange} />}
      {shown === "Models" && <ModelsSection onChange={onChange} />}
      {shown === "Skills" && <SkillsSection />}
      {shown === "MCP" && <McpSection />}
      {shown === "Memory" && <MemorySection onOpen={onOpen} />}
      {shown === "Sessions" && <SessionsSection onOpen={onOpen} onRemoved={onRemoved} />}
    </main>
  );
}

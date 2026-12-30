import { LooksSection } from "./LooksSection";
import type { LooksSectionProps } from "./LooksSection";
import "./SettingsScreen.css";

/** What can be set, all of Fennec over. */
export function SettingsScreen(looks: LooksSectionProps) {
  return (
    <main className="settings">
      <h1>Settings</h1>
      <LooksSection {...looks} />
    </main>
  );
}

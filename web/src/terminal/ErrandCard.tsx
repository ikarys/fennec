import { useState } from "react";
import type { Errand, Word } from "../api/step-types";
import { Button } from "../ui/Button";
import { Code } from "../ui/Code";
import { Icon } from "../ui/Icon";
import "./ErrandCard.css";

/** What runs without asking, and what does not. */
const FENCED =
  "Without asking: reading your files, and changing or deleting those of this folder. Asked all the same: the network, services, Docker, git commits, files elsewhere. Your secrets stay hidden.";

/** Props for {@link ErrandCard}. */
export interface ErrandCardProps {
  errand: Errand;
  onWord: (word: Word) => Promise<unknown>;
}

/** A command the agent asks to run on the machine. It waits until the user says what to do with it. */
export function ErrandCard({ errand, onWord }: ErrandCardProps) {
  const { command, why, by_hand, repeats, programs, all, fences, server } = errand;
  const [scope, setScope] = useState<Word | undefined>(undefined);
  // One scope at a time, from the dropdown. The server refuses one it did not offer.
  const offered: { word: Word; label: string }[] = [];
  if (repeats) offered.push({ word: "session", label: "This exact command" });
  if (programs) offered.push({ word: "programs", label: "This command, any arguments" });
  if (fences) offered.push({ word: "fence", label: "Session, except risky" });
  if (all) offered.push({ word: "all", label: "All commands" });
  return (
    <section className="errand" aria-label="Command to allow">
      <p className="errand__why">
        <Icon name="terminal" />
        <b>{server === "" ? "Run this on your machine?" : `Start the server “${server}” from your folder?`}</b>
        {why}
      </p>
      <Code text={command} language="bash" />
      <div className="errand__acts">
        {!by_hand && (
          <Button kind="primary" hot="a" arm onPress={() => onWord(scope ?? "run")}>
            <Icon name="play" />
            {server === "" ? "Run" : "Start"}
          </Button>
        )}
        {server === "" && (
          <Button kind={by_hand ? "primary" : "plain"} title="You run it yourself: the agent does not see what it gives" onPress={() => onWord("terminal")}>
            <Icon name="terminal" />
            {by_hand ? "Run in the terminal" : "Terminal"}
          </Button>
        )}
        <Button kind="danger" hot="d" onPress={() => onWord("refuse")}>
          <Icon name="close" />
          Refuse
        </Button>
        {offered.length > 0 && (
          <span className="errand__scope">
            <span>Don't ask again for</span>
            <select
              aria-label="Don't ask again for"
              value={scope ?? ""}
              onChange={(event) => setScope(event.target.value === "" ? undefined : (event.target.value as Word))}
            >
              <option value="">Once only</option>
              {offered.map(({ word, label }) => (
                <option key={word} value={word}>
                  {label}
                </option>
              ))}
            </select>
            {scope === "fence" && <span className="errand__fence">{FENCED}</span>}
          </span>
        )}
        {server !== "" && <span>It goes on until you stop it. You find it again under ▶, at the top of the session.</span>}
        {by_hand && <span>It asks for your password: only the terminal can take it.</span>}
      </div>
    </section>
  );
}

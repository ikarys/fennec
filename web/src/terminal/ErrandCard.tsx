import { useState } from "react";
import type { Errand, Word } from "../api/step-types";
import { Button } from "../ui/Button";
import { Code } from "../ui/Code";
import { Icon } from "../ui/Icon";
import "./ErrandCard.css";

/** Props for {@link ErrandCard}. */
export interface ErrandCardProps {
  errand: Errand;
  onWord: (word: Word) => Promise<unknown>;
}

/** A command the agent asks to run on the machine. It waits until the user says what to do with it. */
export function ErrandCard({ errand: { command, why, by_hand, repeats }, onWord }: ErrandCardProps) {
  const [again, setAgain] = useState(false);
  return (
    <section className="errand" aria-label="Command to allow">
      <p className="errand__why">
        <Icon name="terminal" />
        <b>Run this on your machine?</b>
        {why}
      </p>
      <Code text={command} language="bash" />
      <div className="errand__acts">
        {!by_hand && (
          <Button kind="primary" hot="a" arm onPress={() => onWord(again ? "session" : "run")}>
            <Icon name="play" />
            Run
          </Button>
        )}
        <Button kind={by_hand ? "primary" : "plain"} title="You run it yourself: the agent does not see what it gives" onPress={() => onWord("terminal")}>
          <Icon name="terminal" />
          {by_hand ? "Run in the terminal" : "Terminal"}
        </Button>
        <Button kind="danger" hot="d" onPress={() => onWord("refuse")}>
          <Icon name="close" />
          Refuse
        </Button>
        {repeats && (
          <label>
            <input type="checkbox" checked={again} onChange={(event) => setAgain(event.target.checked)} />
            Do not ask again for this exact command in this session
          </label>
        )}
        {by_hand && <span>It asks for your password: only the terminal can take it.</span>}
      </div>
    </section>
  );
}

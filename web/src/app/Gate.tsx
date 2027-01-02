import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { getBrain } from "../api/client";
import { keepKey, onRefused } from "../api/key";
import { Button } from "../ui/Button";
import "./Gate.css";

/** Shows the page, or asks for its key when the server refuses the one it has. */
export function Gate({ children }: { children: ReactNode }) {
  const [refusal, setRefusal] = useState("");
  useEffect(() => onRefused(setRefusal), []);
  const [given, give] = useState("");
  const open = async (): Promise<void> => {
    keepKey(given);
    // A refusal is said again by itself.
    await getBrain().then(
      () => setRefusal(""),
      () => undefined,
    );
  };
  if (refusal === "") return children;
  return (
    <main className="gate">
      <h1>Fennec</h1>
      {/* Where the key is comes between backticks: one click selects it. */}
      <p role="alert">{refusal.split("`").map((part, at) => (at % 2 === 1 ? <code key={at}>{part}</code> : part))}</p>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void open();
        }}
      >
        <input type="text" aria-label="Key" placeholder="Key" autoComplete="off" autoFocus value={given} onChange={(event) => give(event.target.value)} />
        <Button kind="primary" disabled={given.trim() === ""} onPress={open}>
          Open
        </Button>
      </form>
      <p>It keeps what the agent runs from using this page in your place. Asked once in each browser.</p>
    </main>
  );
}

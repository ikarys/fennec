import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { getBrain } from "../api/client";
import { keepKey, onRefused } from "../api/key";
import { Field } from "../ui/Field";
import "./Gate.css";

/** Shows the page, or asks for its key when the server refuses the one it has. */
export function Gate({ children }: { children: ReactNode }) {
  const [refusal, setRefusal] = useState("");
  useEffect(() => onRefused(setRefusal), []);
  const open = async (given: string): Promise<void> => {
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
      <p role="alert">{refusal}</p>
      <Field label="Key" value="" placeholder="Key" autoFocus onSave={open} />
      <p>It keeps what the agent runs from using this page in your place. Asked once in each browser.</p>
    </main>
  );
}

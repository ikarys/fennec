import { useEffect, useState } from "react";
import { getApp } from "../api/client";

/** How often it is read again. */
const EVERY = 2000;

/** Props for {@link AppOutput}. */
export interface AppOutputProps {
  /** The conversation. */
  id: string;
  /** What is already known of it. */
  known: string;
}

/** The end of what the app prints, while it is looked at. */
export function AppOutput({ id, known }: AppOutputProps) {
  const [read, setRead] = useState<string | null>(null);
  useEffect(() => {
    let shown = true;
    // A failure needs no word: the lost link is already said.
    const look = (): void =>
      void getApp(id).then(
        ({ output }) => shown && setRead(output),
        () => undefined,
      );
    look();
    const timer = setInterval(look, EVERY);
    return () => {
      shown = false;
      clearInterval(timer);
    };
  }, [id]);
  return (
    <pre className="preview__output" aria-label="Output of the server">
      {(read ?? known) || "It printed nothing."}
    </pre>
  );
}

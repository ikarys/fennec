import { useEffect, useState } from "react";
import { getDiff } from "../api/client";
import { reason } from "../ui/text";
import "./Diff.css";

/** Props for {@link Diff}. */
export interface DiffProps {
  /** The conversation. */
  id: string;
  path: string;
  /** Changes with the files: the difference is read again. */
  version: number;
}

/** How each first character of a unified diff is drawn. */
const KINDS: Record<string, string> = { "+": "diff__line--new", "-": "diff__line--gone", "@": "diff__line--where" };

/** What changed in a file. */
export function Diff({ id, path, version }: DiffProps) {
  const [text, setText] = useState<string | null>(null);
  useEffect(() => {
    let shown = true;
    const show = (read: string): void => {
      if (shown) setText(read);
    };
    getDiff(id, path).then(show, (error: unknown) => show(reason(error)));
    return () => {
      shown = false;
    };
  }, [id, path, version]);
  if (text === null) return null;
  // The two names at the top repeat the line above.
  const lines = text.trimEnd().split("\n").filter((line, at) => at > 1 || !/^(---|\+\+\+) /.test(line));
  return (
    <div className="diff">
      {lines.map((line, at) => (
        <div key={at} className={`diff__line ${KINDS[line.charAt(0)] ?? ""}`}>
          {line || " "}
        </div>
      ))}
    </div>
  );
}

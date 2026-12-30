import "./DiffLines.css";

/** How each first character of a unified diff is drawn. */
const KINDS: Record<string, string> = { "+": "diff__line--new", "-": "diff__line--gone", "@": "diff__line--where" };

/** Props for {@link DiffLines}. */
export interface DiffLinesProps {
  /** A unified diff of one file. */
  text: string;
}

/** The lines of a diff, those written and those taken away in their colour. */
export function DiffLines({ text }: DiffLinesProps) {
  // The two names at the top repeat what is written above.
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

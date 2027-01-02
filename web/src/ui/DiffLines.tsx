import { useMemo } from "react";
import type { ReactNode } from "react";
import { Icon } from "./Icon";
import { rowsOf } from "./diff-rows";
import type { DiffRow } from "./diff-rows";
import { coloured } from "./languages";
import "./DiffLines.css";

/** Above this many lines nothing is coloured: it would take longer than it helps. */
const COLOURED = 2000;

const SIGNS: Record<DiffRow["kind"], string> = { new: "+", gone: "-", same: " ", where: "" };

/** Props for {@link DiffLines}. */
export interface DiffLinesProps {
  /** A unified diff of one file. */
  text: string;
  /** The name of the file: its end tells how its words are coloured. */
  path?: string;
  /** Called with a line the user has something to say of. Without it, nothing can be said. */
  onLine?: (row: DiffRow) => void;
  /** What stands under a line. */
  under?: (row: DiffRow) => ReactNode;
}

/** The lines of a diff with their numbers, those written and those taken away in their colour. */
export function DiffLines({ text, path = "", onLine, under }: DiffLinesProps) {
  const rows = useMemo(() => rowsOf(text), [text]);
  const language = rows.length > COLOURED ? "" : (path.split(".").at(-1) ?? "").toLowerCase();
  return (
    <div className="diff">
      {rows.map((row, at) => (
        <div key={at}>
          <div className={`diff__line diff__line--${row.kind}`}>
            {row.before !== null || row.after !== null ? (
              <>
                <span className="diff__number" data-number={row.before} />
                <span className="diff__number" data-number={row.after} />
                {onLine && (
                  <button type="button" className="diff__say" title="Comment" aria-label={`Comment on line ${row.after ?? row.before}`} onClick={() => onLine(row)}>
                    <Icon name="plus" />
                  </button>
                )}
                <span className="diff__sign">{SIGNS[row.kind]}</span>
                <Words text={row.text} language={language} />
              </>
            ) : (
              <span>{row.text || " "}</span>
            )}
          </div>
          {under?.(row)}
        </div>
      ))}
    </div>
  );
}

/** One line of code. ponytail: each line alone, so a comment over several lines is only coloured on its first one. */
function Words({ text, language }: { text: string; language: string }) {
  const html = useMemo(() => coloured(text, language), [text, language]);
  return html === null ? <span>{text || " "}</span> : <span dangerouslySetInnerHTML={{ __html: html || " " }} />;
}

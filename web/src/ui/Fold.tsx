import type { ReactNode } from "react";
import "./Fold.css";

/** Props for {@link Fold}. */
export interface FoldProps {
  summary: ReactNode;
  children: ReactNode;
  /** The key that opens and closes it. */
  hot?: string;
  open?: boolean;
  className?: string;
}

/** Details that stay out of the way until asked for. */
export function Fold({ summary, children, hot, open, className = "" }: FoldProps) {
  return (
    <details className={`fold ${className}`} data-fold={hot} open={open}>
      <summary>{summary}</summary>
      {children}
    </details>
  );
}

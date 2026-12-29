import type { ReactNode } from "react";
import "./Fold.css";

/** Props for {@link Fold}. */
export interface FoldProps {
  summary: ReactNode;
  children: ReactNode;
  open?: boolean;
}

/** Details that stay out of the way until asked for. */
export function Fold({ summary, children, open }: FoldProps) {
  return (
    <details className="fold" open={open}>
      <summary>{summary}</summary>
      {children}
    </details>
  );
}

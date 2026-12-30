import type { ReactNode } from "react";
import "./Lines.css";

/** A list of things to set, one by line: its name, a word about it, what can be done. */
export function Lines({ children }: { children: ReactNode }) {
  return <ul className="lines">{children}</ul>;
}

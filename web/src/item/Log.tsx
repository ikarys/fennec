import type { ReactNode } from "react";
import type { Message } from "../api/types";
import { Fold } from "../ui/Fold";
import { Markdown } from "../ui/Markdown";
import { plural } from "../ui/text";
import "./Log.css";

/** Props for {@link Log}. */
export interface LogProps {
  /** Oldest first, as they were said. */
  messages: Message[];
  folded: boolean;
  /** Something that belongs to the log, before the message at this position. */
  inset: { at: number; content: ReactNode } | null;
}

/** What was said, the newest first: it sits right under the line one writes in. */
export function Log({ messages, folded, inset }: LogProps) {
  if (messages.length === 0) return null;
  const lines = messages.map((message, at) => (
    // Positions never change: the log only grows.
    <div key={at}>
      <Said message={message} />
      {inset?.at === at && inset.content}
    </div>
  ));
  lines.reverse();
  if (!folded) return <section className="log">{lines}</section>;
  const summary = (
    <>
      <kbd>l</kbd> Log, {plural(messages.length, "message")}
    </>
  );
  return (
    <Fold summary={summary} hot="l" className="log">
      {lines}
    </Fold>
  );
}

/** One message. */
function Said({ message: { role, text, steps } }: { message: Message }) {
  if (role !== "agent") return <p className={`said said--${role}`}>{text}</p>;
  return (
    <div className="said">
      <Markdown text={text} />
      {steps.length > 0 && (
        <Fold summary={plural(steps.length, "step")}>
          <ul className="said__steps">
            {steps.map((step, at) => (
              <li key={at}>{step}</li>
            ))}
          </ul>
        </Fold>
      )}
    </div>
  );
}

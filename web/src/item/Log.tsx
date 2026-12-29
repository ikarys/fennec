import type { Message } from "../api/types";
import { Fold } from "../ui/Fold";
import { Markdown } from "../ui/Markdown";
import { plural } from "../ui/text";
import "./Log.css";

/** Props for {@link Log}. */
export interface LogProps {
  /** Oldest first, as they were said. */
  messages: Message[];
}

/** What was said, down to the line one writes in. */
export function Log({ messages }: LogProps) {
  return (
    <section className="log" aria-label="Log">
      {messages.map((message, at) => (
        // Positions never change: the log only grows.
        <Said key={at} message={message} />
      ))}
    </section>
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

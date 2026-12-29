import type { Message } from "../api/types";
import { Fold } from "../ui/Fold";
import { Markdown } from "../ui/Markdown";
import { ago, plural } from "../ui/text";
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
function Said({ message: { role, text, steps, at } }: { message: Message }) {
  if (role !== "agent") {
    return (
      <div className={`said said--${role}`}>
        <p>{text}</p>
        {role === "user" && <time className="said__at">{ago(at)}</time>}
      </div>
    );
  }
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

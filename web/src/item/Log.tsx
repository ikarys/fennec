import type { Message } from "../api/types";
import { Said } from "./Said";
import type { GoBack } from "./Said";
import "./Log.css";

/** Props for {@link Log}. */
export interface LogProps {
  /** Oldest first, as they were said. */
  messages: Message[];
  goBack: GoBack;
}

/** What was said, down to the line one writes in. */
export function Log({ messages, goBack }: LogProps) {
  return (
    <section className="log" aria-label="Log">
      {messages.map((message, place) => (
        // Two messages can share a time: the place tells them apart.
        <Said key={`${place} ${message.at}`} message={message} goBack={goBack} />
      ))}
    </section>
  );
}

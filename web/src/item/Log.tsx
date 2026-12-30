import { useRef } from "react";
import type { Doings } from "../api/step-types";
import type { Message } from "../api/types";
import type { Keeping } from "../commands/KeepDialog";
import { StepRows } from "../steps/StepRows";
import { RunContext } from "../ui/CodeBlock";
import { QuoteButton } from "./QuoteButton";
import { Said } from "./Said";
import type { GoBack } from "./Said";
import "./Log.css";

/** Props for {@link Log}. */
export interface LogProps {
  /** Oldest first, as they were said. */
  messages: Message[];
  /** What the agent does now, `null` when it does nothing. */
  live: Doings | null;
  goBack: GoBack;
  keeping: Keeping;
  /** The time of the message that was looked for. */
  found?: number;
}

/** What was said, then what is being done, down to the line one writes in. */
export function Log({ messages, live, goBack, keeping, found }: LogProps) {
  const log = useRef<HTMLElement>(null);
  return (
    <section className="log" aria-label="Chat" ref={log}>
      <QuoteButton within={log} />
      {messages.map((message, place) => (
        // Two messages can share a time: the place tells them apart.
        <Said key={`${place} ${message.at}`} message={message} goBack={goBack} keeping={keeping} found={message.at === found} />
      ))}
      {live !== null && (
        // A block that is being written is not whole: nothing runs it yet.
        <RunContext value={null}>
          <div className="said" aria-busy="true">
            <StepRows rows={live.rows} live />
          </div>
        </RunContext>
      )}
    </section>
  );
}

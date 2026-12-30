import { useId, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import type { Brain, ComposerState, MindChange } from "../api/types";
import { MindMenus } from "../mind/MindMenus";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Line } from "./Line";
import { useKept } from "./useKept";
import "./Composer.css";

/** Props for {@link Composer}. */
export interface ComposerProps {
  /** Where the words go: what is typed and not sent stays there. */
  place: string;
  state: ComposerState;
  /** Who answers, `null` when that is not chosen here. */
  brain: Brain | null;
  /** Nothing can be said here: only what went wrong shows. What was typed stays. */
  closed: boolean;
  /** What went wrong last, "" when nothing did. */
  error: string;
  /** Chooses who answers, from the next message on. */
  onMind: (change: MindChange) => Promise<unknown>;
  /** Sends; resolves to whether it went. */
  onSend: (text: string) => Promise<boolean>;
  onStop: () => Promise<unknown>;
  /** Hands the work over, with what is written; resolves to whether it went. */
  onHandOver: (text: string) => Promise<boolean>;
  /** Moves in the tree, from an empty line. */
  onMove: (step: 1 | -1) => void;
}

/** The line one writes in. It says where the words go, so that it never needs guessing. */
export function Composer(props: ComposerProps) {
  const { place, state, brain, closed, error, onMind, onSend, onStop, onHandOver, onMove } = props;
  const [text, setText] = useKept(place);
  const [sending, setSending] = useState(false);
  const field = useRef<HTMLTextAreaElement>(null);
  const id = useId();

  const give = async (to: (text: string) => Promise<boolean>): Promise<void> => {
    const said = text.trim();
    if (sending) return;
    setSending(true);
    const sent = await to(said);
    setSending(false);
    // What was typed meanwhile stays.
    if (sent) setText((now) => (now.trim() === said ? "" : now));
  };
  const send = async (): Promise<void> => {
    if (text.trim() !== "" && state.can_send) await give(onSend);
  };
  const takeNext = (): void => {
    setText(() => state.next);
    field.current?.focus();
  };
  const offers = text === "" && state.next !== "";
  const press = (event: KeyboardEvent): void => {
    if (offers && event.key === "Tab" && !event.shiftKey) {
      event.preventDefault();
      takeNext();
    } else if (text === "" && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
      event.preventDefault();
      onMove(event.key === "ArrowDown" ? 1 : -1);
    }
  };
  return (
    <div className="composer">
      {error !== "" && (
        <p className="composer__error" role="alert">
          {error}
        </p>
      )}
      {state.leave !== "" && (
        <p className="composer__leave" aria-live="polite">
          {state.leave}
        </p>
      )}
      {!closed && brain !== null && brain.note !== "" && (
        <p className="composer__leave" aria-live="polite">
          {brain.note}
        </p>
      )}
      <div className="composer__box" hidden={closed}>
        <Line
          id={id}
          ref={field}
          label="Message"
          placeholder={state.next || state.placeholder}
          text={text}
          onText={(typed) => setText(() => typed)}
          onSend={() => void send()}
          onKey={press}
        />
        <div className="composer__bar">
          <label className="composer__target" htmlFor={id}>
            {state.target}
          </label>
          {brain !== null && <MindMenus brain={brain} onChange={onMind} />}
          {offers && (
            <Button kind="quiet" title="Put this in the line, to change or send" onPress={takeNext}>
              Use <kbd>Tab</kbd>
            </Button>
          )}
          {state.can_stop && (
            <Button kind="danger" hot="s" arm onPress={onStop}>
              <Icon name="stop" />
              Stop
            </Button>
          )}
          {state.can_hand_over && (
            <Button kind="quiet" hot="h" arm onPress={() => give(onHandOver)}>
              I leave you to it
            </Button>
          )}
          <Button kind="primary" title="Enter sends, Shift+Enter starts a line" disabled={!state.can_send} onPress={send}>
            <Icon name="send" />
            Send
          </Button>
        </div>
      </div>
    </div>
  );
}

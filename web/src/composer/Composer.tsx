import { useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import type { ComposerState } from "../api/types";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import "./Composer.css";

/** Props for {@link Composer}. */
export interface ComposerProps {
  state: ComposerState;
  /** Nothing can be said here: only what went wrong shows. What was typed stays. */
  closed: boolean;
  /** What went wrong last, "" when nothing did. */
  error: string;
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
  const { state, closed, error, onSend, onStop, onHandOver, onMove } = props;
  const [text, setText] = useState("");
  const [sending, setSending] = useState(false);
  const field = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    const line = field.current;
    if (line === null) return;
    line.style.height = "auto";
    line.style.height = `${Math.min(220, line.scrollHeight)}px`;
  }, [text, state.next]);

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
    setText(state.next);
    field.current?.focus();
  };
  const offers = text === "" && state.next !== "";
  const press = (event: KeyboardEvent): void => {
    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      void send();
    } else if (offers && event.key === "Tab" && !event.shiftKey) {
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
      <div className="composer__row" hidden={closed}>
        <label className="composer__target" htmlFor="composer">
          {state.target} ›
        </label>
        <textarea
          id="composer"
          ref={field}
          className="composer__input"
          rows={1}
          aria-label="Message"
          placeholder={state.next || state.placeholder}
          value={text}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={press}
        />
        <div className="composer__actions">
          <kbd className="composer__hint" aria-hidden="true">
            /
          </kbd>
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
          <Button kind="icon" title="Send (Enter)" disabled={!state.can_send} onPress={send}>
            <Icon name="send" />
          </Button>
        </div>
      </div>
    </div>
  );
}

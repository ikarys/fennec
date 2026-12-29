import { useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import type { ComposerState } from "../api/types";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import "./Composer.css";

/** Props for {@link Composer}. */
export interface ComposerProps {
  state: ComposerState;
  /** What went wrong last, "" when nothing did. */
  error: string;
  /** Sends; resolves to whether it went. */
  onSend: (text: string) => Promise<boolean>;
  onStop: () => Promise<unknown>;
  onHandOver: () => Promise<unknown>;
  /** Moves in the queue, from an empty line. */
  onMove: (step: 1 | -1) => void;
  /** Shows what the agent made, when it is not shown. */
  onPage?: () => void;
  /** Picks a folder, for a new request. */
  onPickFolder?: () => void;
}

/** The line one writes in. It says where the words go, so that it never needs guessing. */
export function Composer(props: ComposerProps) {
  const { state, error, onSend, onStop, onHandOver, onMove, onPage, onPickFolder } = props;
  const [text, setText] = useState("");
  const [sending, setSending] = useState(false);
  const field = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    const line = field.current;
    if (line === null) return;
    line.style.height = "auto";
    line.style.height = `${Math.min(220, line.scrollHeight)}px`;
  }, [text]);

  const send = async (): Promise<void> => {
    const said = text.trim();
    if (said === "" || sending || !state.can_send) return;
    setSending(true);
    const sent = await onSend(said);
    setSending(false);
    // What was typed meanwhile stays.
    if (sent) setText((now) => (now.trim() === said ? "" : now));
  };
  const press = (event: KeyboardEvent): void => {
    if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
      event.preventDefault();
      void send();
    } else if (text === "" && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
      event.preventDefault();
      onMove(event.key === "ArrowDown" ? 1 : -1);
    }
  };
  return (
    <div className="composer">
      <div className="composer__row">
        <label className="composer__target" htmlFor="composer">
          {state.target} ›
        </label>
        <textarea
          id="composer"
          ref={field}
          className="composer__input"
          rows={1}
          aria-label="Message"
          placeholder={state.placeholder}
          value={text}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={press}
        />
        <div className="composer__actions">
          <kbd className="composer__hint" aria-hidden="true">
            /
          </kbd>
          {state.can_stop && (
            <Button kind="danger" hot="s" arm onPress={onStop}>
              <Icon name="stop" />
              Stop
            </Button>
          )}
          {state.can_hand_over && (
            <Button kind="quiet" hot="h" arm onPress={onHandOver}>
              I leave you to it
            </Button>
          )}
          {onPage !== undefined && (
            <Button kind="quiet" hot="p" onPress={onPage}>
              Page
            </Button>
          )}
          {onPickFolder !== undefined && (
            <Button kind="quiet" onPress={onPickFolder}>
              Pick a folder
            </Button>
          )}
          <Button kind="icon" title="Send (Enter)" disabled={!state.can_send} onPress={send}>
            <Icon name="send" />
          </Button>
        </div>
      </div>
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
    </div>
  );
}

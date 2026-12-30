import { useId, useRef, useState } from "react";
import type { ClipboardEvent, DragEvent, KeyboardEvent } from "react";
import type { Here } from "../api/client";
import type { Brain, ComposerState, MindChange, Waiting } from "../api/types";
import { CommandList, optionOf } from "../commands/CommandList";
import { Expects } from "../commands/Expects";
import { useCommands } from "../commands/useCommands";
import { MindMenus } from "../mind/MindMenus";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Line } from "./Line";
import { useQuoted, withFile, withQuote } from "./quote";
import { WaitingRow } from "./WaitingRow";
import { moveKept, useKept } from "./useKept";
import "./Composer.css";

/** Props for {@link Composer}. */
export interface ComposerProps {
  /** Where the words go: what is typed and not sent stays there. */
  place: string;
  /** Which commands can be called there. */
  here: Here;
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
  /** Takes back a message that waits, named by its time; resolves to whether it was still time. */
  onUnsay: (at: number) => Promise<boolean>;
  /** Hands the work over, with what is written; resolves to whether it went. */
  onHandOver: (text: string) => Promise<boolean>;
  /** Hands a file to the agent; resolves to the place it went and its path there, `null` when it did not go. */
  onGive: (file: File) => Promise<{ place: string; path: string } | null>;
  /** Starts another session. */
  onNew: () => void;
  /** Moves in the tree, from an empty line. */
  onMove: (step: 1 | -1) => void;
}

/** The line one writes in. It says where the words go, so that it never needs guessing. */
export function Composer(props: ComposerProps) {
  const { place, here, state, brain, closed, error, onMind, onSend, onStop, onUnsay, onHandOver, onGive, onNew, onMove } = props;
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
    if (text.trim() !== "") await give(onSend);
  };
  const takeNext = (): void => {
    setText(() => state.next);
    field.current?.focus();
  };
  /** Puts a message that waits back in the line, before what is being typed. */
  const change = async ({ text: said, at }: Waiting): Promise<void> => {
    if (!(await onUnsay(at))) return;
    setText((now) => (now.trim() === "" ? said : `${said}\n${now}`));
    field.current?.focus();
  };
  useQuoted((passage) => {
    setText((now) => withQuote(now, passage));
    field.current?.focus();
  });
  /** Hands over the files pasted or dropped, and names each in the line. Resolves once all went. */
  const take = async (files: FileList): Promise<void> => {
    for (const file of files) {
      const given = await onGive(file);
      if (given === null) return;
      const name = (now: string): string => withFile(now, given.path);
      // A session that this file started takes what was typed before it.
      if (given.place === place) setText(name);
      else moveKept(place, given.place, name);
    }
    field.current?.focus();
  };
  const carried = (event: ClipboardEvent | DragEvent, files: FileList | undefined): void => {
    if (closed || files === undefined || files.length === 0) return;
    event.preventDefault();
    void take(files);
  };
  const commands = useCommands(text, here, (picked) => {
    setText(() => (picked.do === "write" ? picked.text : ""));
    field.current?.focus();
    if (picked.do === "model") void onMind({ model: picked.model });
    if (picked.do === "new") onNew();
  });
  const list = `${id}-commands`;
  const offers = text === "" && state.next !== "";
  const press = (event: KeyboardEvent): void => {
    if (commands.press(event)) return;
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
      {state.waiting.map((message) => (
        <WaitingRow key={message.at} message={message} onChange={() => change(message)} onRemove={() => onUnsay(message.at)} />
      ))}
      {!closed && <CommandList id={list} picks={commands.picks} chosen={commands.chosen} onPoint={commands.point} onPick={commands.pick} />}
      {!closed && commands.picks.length === 0 && commands.command !== null && <Expects command={commands.command} />}
      <div
        className="composer__box"
        hidden={closed}
        onPaste={(event) => carried(event, event.clipboardData.files)}
        onDragOver={(event) => event.dataTransfer.types.includes("Files") && event.preventDefault()}
        onDrop={(event) => carried(event, event.dataTransfer.files)}
      >
        <Line
          id={id}
          ref={field}
          label="Message"
          placeholder={state.next || state.placeholder}
          text={text}
          onText={(typed) => setText(() => typed)}
          onSend={() => void send()}
          onKey={press}
          list={commands.picks.length > 0 ? { id: list, chosen: optionOf(list, commands.chosen) } : undefined}
        />
        <div className="composer__bar">
          <label className="composer__target" htmlFor={id}>
            {state.target}
          </label>
          {brain !== null && <MindMenus brain={brain} onChange={onMind} />}
          <div className="composer__acts">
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
            <Button kind="primary" title="Enter sends, Shift+Enter starts a line" onPress={send}>
              <Icon name="send" />
              Send
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}

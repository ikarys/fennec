import { useId, useRef, useState } from "react";
import { flushSync } from "react-dom";
import type { ClipboardEvent, DragEvent, KeyboardEvent } from "react";
import type { Here } from "../api/client";
import type { Brain, ComposerState, Gauge, Handed, Host, MindChange, Pick, Waiting } from "../api/types";
import { stay } from "../app/useAddress";
import { calling } from "../commands/calling";
import { CommandList, optionOf } from "../commands/CommandList";
import { Expects } from "../commands/Expects";
import { useCalled } from "../commands/useCalled";
import { useCommands } from "../commands/useCommands";
import { ContextLine } from "../context/ContextLine";
import { HandedFiles } from "../files/HandedFiles";
import { HostMenu } from "../host/HostMenu";
import { MindMenu } from "../mind/MindMenu";
import { Button } from "../ui/Button";
import { Failure } from "../ui/Failure";
import { Icon } from "../ui/Icon";
import { IconChoice } from "../ui/IconChoice";
import { FilingMenu } from "./FilingMenu";
import { LaunchMenu } from "./LaunchMenu";
import { Line } from "./Line";
import { useQuoted, withQuote } from "./quote";
import { WaitingRow } from "./WaitingRow";
import { moveKept, together, useKept } from "./useKept";
import "./Composer.css";

/** Props for {@link Composer}. */
export interface ComposerProps {
  /** Where the words go: what is typed and not sent stays there. */
  place: string;
  /** The conversation of its side, "" for a new request. It is there before it is read. */
  side: string;
  /** Which commands can be called there. */
  here: Here;
  state: ComposerState;
  /** Who answers, `null` when that is not chosen here. */
  brain: Brain | null;
  /** Who the user talks to, `null` when that is not chosen here. */
  host: Host | null;
  onHost: (host: Host) => unknown;
  /** Nothing can be said here: only what went wrong shows. What was typed stays. */
  closed: boolean;
  /** Who can put its files in its folder, empty when there is nothing to choose. */
  filing: Pick[];
  onFiling: (filing: string) => Promise<unknown>;
  /** Who gives the word for the commands on the machine, empty while it is the user, each time. */
  leave: Pick[];
  onLeave: (leave: string) => Promise<unknown>;
  /** Address of the files of the conversation, ended by `/`. */
  filesUrl: string;
  /** What went wrong last, "" when nothing did. */
  error: string;
  /** What the system said of it, "" when the words hold it all. */
  detail: string;
  /** Chooses who answers, from the next message on. */
  onMind: (change: MindChange) => Promise<unknown>;
  /** Sends, with the files at these paths; resolves to whether it went. */
  onSend: (text: string, files: string[]) => Promise<boolean>;
  onStop: () => Promise<unknown>;
  /** Takes back a message that waits, named by its time; resolves to whether it was still time. */
  onUnsay: (at: number) => Promise<boolean>;
  /** Stops what runs for a message that waits, named by its time, or for the notes left to a work when none is named. */
  onHurry: (at?: number) => Promise<unknown>;
  /** Hands the work over, with what is written, to a workflow or to the agent alone (""); resolves to whether it went. */
  onHandOver: (text: string, files: string[], flow: string) => Promise<boolean>;
  /** Lets a team that was stopped go on. */
  onGoOn: () => Promise<unknown>;
  /**
   * Hands a file to the agent, `into` the place where the one before it went; resolves to the place it went and what it is
   * there, `null` when it did not go. With `left`, the user is no longer there.
   */
  onGive: (file: File, into?: string) => Promise<{ place: string; file: Handed; left: boolean } | null>;
  /** Starts another session. */
  onNew: () => void;
  /** How full the model is, `null` when there is nothing to say of it. */
  context: Gauge | null;
  /** Sums up the conversation, to make room. */
  onCompact: () => Promise<unknown>;
  /** Moves in the tree, from an empty line. */
  onMove: (step: 1 | -1) => void;
}

/** The line one writes in. It says where the words go, so that it never needs guessing. */
export function Composer(props: ComposerProps) {
  const { place, side, here, state, brain, host, onHost, filing, onFiling, leave, onLeave, closed, filesUrl, error, detail, onMind, onSend, onStop, onUnsay, onHurry, onHandOver, onGoOn, onGive, onNew, context, onCompact, onMove } = props;
  const [{ text, files }, change] = useKept(place);
  const setText = (to: (now: string) => string): void => change((now) => ({ text: to(now.text) }));
  /** Whether the user is still where they sent the last words, while these go: a second Enter would send them twice. */
  const sending = useRef<(() => boolean) | null>(null);
  /** Files are on their way: a message sent now would leave without them. */
  const [taking, setTaking] = useState(false);
  /** What was pressed to leave: who does the work is picked beside it. */
  const [leaving, setLeaving] = useState<Element | null>(null);
  const handing = useRef<HTMLSpanElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const id = useId();
  /** Where the caret was seen last, and in which words: at the end of any other ones. */
  const [caret, setCaret] = useState({ text: "", at: 0 });
  const called = calling(text, caret.text === text ? caret.at : text.length);

  const give = async (to: ComposerProps["onSend"]): Promise<void> => {
    const said = text.trim();
    if (taking || sending.current?.()) return;
    // Making a session takes seconds: a new request asked for meanwhile does not wait for it.
    const still = stay(side);
    sending.current = still;
    const paths = files.map((file) => file.path);
    const sent = await to(said, paths);
    if (sending.current === still) sending.current = null;
    // What was typed or added meanwhile stays.
    if (sent) change((now) => ({ text: now.text.trim() === said ? "" : now.text, files: now.files.filter((file) => !paths.includes(file.path)) }));
  };
  const send = async (): Promise<void> => {
    if (text.trim() !== "" || files.length > 0) await give(onSend);
  };
  const takeNext = (): void => {
    change(() => ({ text: state.next, files: state.next_files }));
    field.current?.focus();
  };
  /** Puts a message that waits back in the line, before what is being typed. */
  const takeBack = async ({ text: said, files: given, at }: Waiting): Promise<void> => {
    if (!(await onUnsay(at))) return;
    change((now) => together({ text: said, files: given }, now));
    field.current?.focus();
  };
  useQuoted(place, (passage) => {
    setText((now) => withQuote(now, passage));
    field.current?.focus();
  });
  /** Hands over the files picked, pasted or dropped: they show above the words. Resolves once all went. */
  const take = async (picked: File[]): Promise<void> => {
    setTaking(true);
    let into: string | undefined;
    for (const file of picked) {
      const given = await onGive(file, into);
      if (given === null) break;
      into = given.place;
      // A session that this file started takes what was typed before it, unless the user went on typing for another one.
      if (given.place !== place && !given.left) moveKept(place, given.place);
      change((now) => ({ files: [...now.files, given.file] }), given.place);
    }
    setTaking(false);
    field.current?.focus();
  };
  const carried = (event: ClipboardEvent | DragEvent, given: FileList | undefined): void => {
    if (closed || given === undefined || given.length === 0) return;
    event.preventDefault();
    void take([...given]);
  };
  const commands = useCommands(called?.typed ?? "", here, (picked) => {
    const next = (picked.do === "write" && called?.put(picked.text)) || { text: "", caret: 0 };
    flushSync(() => {
      setText(() => next.text);
      setCaret({ text: next.text, at: next.caret });
    });
    field.current?.focus();
    field.current?.setSelectionRange(next.caret, next.caret);
    if (picked.do === "model") void onMind({ model: picked.model });
    if (picked.do === "new") onNew();
    if (picked.do === "compact") void onCompact();
  });
  const first = useCalled(text, here);
  const list = `${id}-commands`;
  const offers = text === "" && files.length === 0 && (state.next !== "" || state.next_files.length > 0);
  const unsaid = state.wants_words && text.trim() === "";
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
      {error !== "" && <Failure said={error} detail={detail} />}
      {state.leave !== "" && (
        <p className="composer__leave" aria-live="polite">
          {state.leave}
          {state.can_hurry && (
            <Button kind="icon" title="Send now" onPress={() => onHurry()}>
              <Icon name="send" />
            </Button>
          )}
        </p>
      )}
      {!closed && brain !== null && brain.note !== "" && (
        <p className="composer__leave" aria-live="polite">
          {brain.note}
        </p>
      )}
      {state.waiting.map((message) => (
        <WaitingRow
          key={message.at}
          message={message}
          filesUrl={filesUrl}
          onHurry={() => onHurry(message.at)}
          onChange={() => takeBack(message)}
          onRemove={() => onUnsay(message.at)}
        />
      ))}
      {!closed && context !== null && <ContextLine key={place} id={here.id} gauge={context} works={state.can_stop} onCompact={onCompact} />}
      {!closed && <CommandList id={list} picks={commands.picks} chosen={commands.chosen} onPoint={commands.point} onPick={commands.pick} />}
      {!closed && commands.picks.length === 0 && commands.command !== null && <Expects command={commands.command} />}
      <div
        className="composer__box"
        hidden={closed}
        onPaste={(event) => carried(event, event.clipboardData.files)}
        onDragOver={(event) => event.dataTransfer.types.includes("Files") && event.preventDefault()}
        onDrop={(event) => carried(event, event.dataTransfer.files)}
      >
        <HandedFiles files={files} url={filesUrl} onRemove={(path) => change((now) => ({ files: now.files.filter((file) => file.path !== path) }))} />
        <Line
          id={id}
          ref={field}
          label="Message"
          placeholder={state.next || state.placeholder}
          text={text}
          called={first}
          onText={(typed, at) => {
            setText(() => typed);
            setCaret({ text: typed, at });
          }}
          onCaret={(at) => setCaret({ text, at })}
          onSend={() => void send()}
          onKey={press}
          list={commands.picks.length > 0 ? { id: list, chosen: optionOf(list, commands.chosen) } : undefined}
        />
        <div className="composer__bar">
          <input
            ref={picker}
            type="file"
            multiple
            hidden
            aria-label="Files to add"
            onChange={(event) => {
              const picked = [...(event.target.files ?? [])];
              // The same file can be picked again.
              event.target.value = "";
              void take(picked);
            }}
          />
          <Button kind="icon" title="Add files or pictures" disabled={taking} onPress={() => picker.current?.click()}>
            <Icon name="clip" />
          </Button>
          {filing.length > 0 && <FilingMenu picks={filing} onPick={onFiling} />}
          {leave.length > 0 && <IconChoice icon="shield" lit label="Who allows the commands on your machine" picks={leave} onPick={onLeave} />}
          {host !== null && <HostMenu host={host} onPick={onHost} />}
          {brain !== null && brain.told !== "" && <MindMenu brain={brain} onChange={onMind} />}
          <div className="composer__acts">
            {offers && (
              <Button kind="quiet" title="Put this in the line, to change or send" onPress={takeNext}>
                Use <kbd>Tab</kbd>
              </Button>
            )}
            {state.can_stop && (
              <Button kind="danger" bare title="Stop" hot="s" arm onPress={onStop}>
                <Icon name="stop" />
              </Button>
            )}
            {state.unfinished !== "" && (
              <Button kind="quiet" title="It takes its work up where it stopped" onPress={onGoOn}>
                <Icon name="play" />
                Let {state.unfinished} go on
              </Button>
            )}
            {state.can_hand_over && (
              <span ref={handing}>
                <Button
                  // On a new request it is a choice to make: it has its word.
                  kind={place === "new" ? "plain" : "icon"}
                  title={unsaid ? "Hand over: say what you want first" : "Hand over: a plan first, then it works without you"}
                  hot="h"
                  disabled={unsaid || taking}
                  onPress={() => setLeaving(handing.current)}
                >
                  <Icon name="tasks" />
                  {place === "new" && <span className="composer__word">Hand over</span>}
                </Button>
              </span>
            )}
            <Button kind="primary" bare title="Send" disabled={taking || (text.trim() === "" && files.length === 0)} onPress={send}>
              <Icon name="send" />
            </Button>
          </div>
        </div>
      </div>
      {leaving !== null && (
        <LaunchMenu
          from={leaving}
          onClose={() => setLeaving(null)}
          onPick={(flow) => {
            setLeaving(null);
            void give((said, paths) => onHandOver(said, paths, flow));
          }}
        />
      )}
    </div>
  );
}

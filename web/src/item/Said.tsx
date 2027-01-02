import { useContext, useState } from "react";
import type { ReactNode } from "react";
import type { Keep, Message, Offer } from "../api/types";
import { KeepDialog } from "../commands/KeepDialog";
import type { Keeping } from "../commands/KeepDialog";
import { Received } from "../commands/Received";
import { Portrait } from "../factory/Portrait";
import { HandedFiles } from "../files/HandedFiles";
import { WorkFold } from "../steps/WorkFold";
import { Button } from "../ui/Button";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { Failure } from "../ui/Failure";
import { FlairIcon } from "../ui/Flair";
import { Icon } from "../ui/Icon";
import { FilesContext, Markdown } from "../ui/Markdown";
import { ago } from "../ui/text";
import { EditField } from "./EditField";
import { Keeps } from "./Keeps";
import { MessageActions } from "./MessageActions";
import { RanCommand } from "./RanCommand";
import "./Said.css";

/** What a message can have done in its session. It is named by the time it was said. */
export interface GoBack {
  /** Asks its request again, or this text in its place; resolves to whether it went. */
  replay: (at: number, text?: string, files?: string[]) => Promise<boolean>;
  /** Goes on another way from it, in a new session. */
  fork: (at: number) => Promise<unknown>;
  /** Has the plan that could not be written asked again. */
  plan: () => Promise<unknown>;
  /** Files no longer go to the folder without a word of the user. */
  askFirst: () => Promise<unknown>;
  /** Brings back the files that were just dropped. */
  restore: () => Promise<unknown>;
  /** Shows the files that went in the folder. */
  files: () => void;
  /** Keeps a fact it proposes, as the user words it, or drops it. Resolves to whether it was done. */
  keepFact: (at: number, offer: string, keep: Pick<Keep, "place" | "text"> | null) => Promise<boolean>;
}

/** Props for {@link Said}. */
export interface SaidProps {
  message: Message;
  goBack: GoBack;
  keeping: Keeping;
  /** It is the one that was looked for. */
  found?: boolean;
}

/** One message, with what can be done with it. */
export function Said({ message, goBack, keeping, found = false }: SaidProps) {
  const { role, text, work, at, failed, offers, keeps } = message;
  /** What was picked and waits for a word of the user. */
  const [open, setOpen] = useState<Offer | null>(null);
  const close = (): void => setOpen(null);
  const pick = (offer: Offer): void | Promise<unknown> => {
    if (offer.kind === "copy") return navigator.clipboard.writeText(text);
    if (offer.kind === "fork") return goBack.fork(at);
    if (offer.kind === "plan") return goBack.plan();
    if (offer.kind === "ask_first") return goBack.askFirst();
    if (offer.kind === "restore") return goBack.restore();
    if (offer.kind === "see") return goBack.files();
    if (offer.kind === "replay" && offer.warning === "") return goBack.replay(at);
    setOpen(offer);
  };
  const look = (kind: string): string => ["said", kind, found && "said--found"].filter(Boolean).join(" ");
  const editing = open?.kind === "edit";
  if (failed) {
    return (
      <div className={look("said--failed")}>
        {work !== null && <WorkFold work={work} />}
        <Failure said={text} detail={message.detail}>
          {offers.map((offer) => (
            <Button key={offer.kind} kind="plain" onPress={() => pick(offer)}>
              <Icon name="reload" />
              {offer.kind === "plan" ? "Plan again" : "Ask again"}
            </Button>
          ))}
        </Failure>
      </div>
    );
  }
  if (message.summed) {
    return (
      <div className={look("said--system said--summed")}>
        <p>{text}</p>
        {work !== null && <WorkFold work={work} />}
      </div>
    );
  }
  if (message.ran !== undefined) return <RanCommand command={text} ran={message.ran} look={look("said--ran")} />;
  const actions = offers.length > 0 && <MessageActions offers={offers} onPick={pick} />;
  return (
    <div className={look(role === "agent" ? "" : `said--${role}`)}>
      {work !== null && <WorkFold work={work} />}
      {editing ? (
        <EditField text={text} files={message.files} warning={open.warning} onSend={(other, files) => goBack.replay(at, other, files)} onClose={close} />
      ) : (
        <Words message={message} actions={actions} />
      )}
      {keeps.length > 0 && <Keeps keeps={keeps} onKeep={(offer, keep) => goBack.keepFact(at, offer, keep)} />}
      {!editing && message.prompt.length > 0 && <Received prompt={message.prompt} />}
      {open?.kind === "keep" && <KeepDialog text={text} project={keeping.project} onSave={keeping.save} onClose={close} />}
      {open?.kind === "replay" && (
        <ConfirmDialog title="Ask this again?" yes="Drop and ask again" no="Cancel" onConfirm={() => goBack.replay(at)} onClose={close}>
          {open.warning}
        </ConfirmDialog>
      )}
    </div>
  );
}

/** Props for {@link Words}. */
interface WordsProps {
  message: Message;
  /** What can be done with it: beside a request, under an answer. */
  actions: ReactNode;
}

/** What a message says. */
function Words({ message: { role, by, text, files, command, time, speed, at, note }, actions }: WordsProps) {
  const url = useContext(FilesContext)?.url ?? "";
  if (role !== "agent") {
    return (
      <div className="said__line">
        <div className="said__words">
          {text !== "" && (
            <p>
              {command !== "" && <span className="said__command">{command}</span>}
              {text.slice(command.length)}
            </p>
          )}
          <HandedFiles files={files} url={url} />
        </div>
        {actions}
        {note !== "" && <span className="said__note">{note}</span>}
        {role === "user" && <time className="said__at">{ago(at)}</time>}
      </div>
    );
  }
  // It stopped to do something else: what it did is all there is.
  if (text === "") return null;
  return (
    <>
      {by !== null && (
        <p className="said__by">
          <Portrait face={by} />
          {by.name}
        </p>
      )}
      <Markdown text={text} />
      <footer className="said__foot">
        {actions}
        {time !== "" && (
          <span title="How long it took">
            <FlairIcon hue="teal" name="clock" />
            {time}
          </span>
        )}
        {speed !== "" && (
          <span title="How fast the model wrote, on average">
            <FlairIcon hue="pink" name="usage" />
            {speed}
          </span>
        )}
      </footer>
    </>
  );
}

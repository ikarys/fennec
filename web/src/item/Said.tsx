import { useState } from "react";
import type { ReactNode } from "react";
import type { Message, Offer } from "../api/types";
import { Button } from "../ui/Button";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { Fold } from "../ui/Fold";
import { Icon } from "../ui/Icon";
import { Markdown } from "../ui/Markdown";
import { ago, plural } from "../ui/text";
import { EditField } from "./EditField";
import { MessageActions } from "./MessageActions";
import "./Said.css";

/** How to go back to a message. It is named by the time it was said. */
export interface GoBack {
  /** Asks its request again, or this text in its place; resolves to whether it went. */
  replay: (at: number, text?: string) => Promise<boolean>;
  /** Goes on another way from it, in a new session. */
  fork: (at: number) => Promise<unknown>;
}

/** Props for {@link Said}. */
export interface SaidProps {
  message: Message;
  goBack: GoBack;
}

/** One message, with what can be done with it. */
export function Said({ message, goBack }: SaidProps) {
  const { role, text, at, failed, offers } = message;
  /** What was picked and waits for a word of the user. */
  const [open, setOpen] = useState<Offer | null>(null);
  const close = (): void => setOpen(null);
  const pick = (offer: Offer): void | Promise<unknown> => {
    if (offer.kind === "copy") return navigator.clipboard.writeText(text);
    if (offer.kind === "fork") return goBack.fork(at);
    if (offer.kind === "replay" && offer.warning === "") return goBack.replay(at);
    setOpen(offer);
  };
  const editing = open?.kind === "edit";
  if (failed) {
    return (
      <div className="said said--failed">
        <p role="alert">{text}</p>
        {offers.map((offer) => (
          <Button key={offer.kind} kind="plain" onPress={() => pick(offer)}>
            <Icon name="reload" />
            Ask again
          </Button>
        ))}
      </div>
    );
  }
  const actions = offers.length > 0 && <MessageActions offers={offers} onPick={pick} />;
  return (
    <div className={role === "agent" ? "said" : `said said--${role}`}>
      {editing ? (
        <EditField text={text} warning={open.warning} onSend={(other) => goBack.replay(at, other)} onClose={close} />
      ) : (
        <Words message={message} actions={actions} />
      )}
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
function Words({ message: { role, text, steps, at }, actions }: WordsProps) {
  if (role !== "agent") {
    return (
      <div className="said__line">
        <p>{text}</p>
        {actions}
        {role === "user" && <time className="said__at">{ago(at)}</time>}
      </div>
    );
  }
  return (
    <>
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
      <footer className="said__foot">{actions}</footer>
    </>
  );
}

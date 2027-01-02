import type { Offer } from "../api/types";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import { useCopied } from "../ui/useCopied";
import "./MessageActions.css";

/** How each one is drawn. `said`: its name shows. */
const LOOKS: Record<Offer["kind"], { icon: IconName; name: string; said?: boolean }> = {
  copy: { icon: "copy", name: "Copy" },
  keep: { icon: "command", name: "Make it a command" },
  fork: { icon: "fork", name: "Fork into a new session" },
  edit: { icon: "edit", name: "Edit and ask again" },
  replay: { icon: "reload", name: "Ask again" },
  plan: { icon: "reload", name: "Plan again" },
  see: { icon: "files", name: "See the files", said: true },
  restore: { icon: "undo", name: "Undo", said: true },
  ask_first: { icon: "folder", name: "Ask me again", said: true },
};

/** Props for {@link MessageActions}. */
export interface MessageActionsProps {
  offers: Offer[];
  /** Does what was picked. */
  onPick: (offer: Offer) => void | Promise<unknown>;
}

/** What can be done with a message: beside a request, it shows when one goes there. */
export function MessageActions({ offers, onPick }: MessageActionsProps) {
  const [copied, markCopied] = useCopied();
  return (
    <div className="acts" role="group" aria-label="Message">
      {offers.map((offer) => {
        const { icon, name, said = false } = LOOKS[offer.kind];
        const done = offer.kind === "copy" && copied;
        return (
          <Button
            key={offer.kind}
            kind={said ? "quiet" : "icon"}
            title={done ? "Copied" : name}
            onPress={async () => {
              await onPick(offer);
              if (offer.kind === "copy") markCopied();
            }}
          >
            <Icon name={done ? "check" : icon} />
            {said && name}
          </Button>
        );
      })}
    </div>
  );
}

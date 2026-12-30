import { useEffect, useState } from "react";
import type { Offer } from "../api/types";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import "./MessageActions.css";

/** How long a copy is said to be done, in milliseconds. */
const SAID_FOR = 1_500;

const LOOKS: Record<Offer["kind"], { icon: IconName; name: string }> = {
  copy: { icon: "copy", name: "Copy" },
  fork: { icon: "fork", name: "Fork into a new session" },
  edit: { icon: "edit", name: "Edit and ask again" },
  replay: { icon: "reload", name: "Ask again" },
};

/** Props for {@link MessageActions}. */
export interface MessageActionsProps {
  offers: Offer[];
  /** Does what was picked. */
  onPick: (offer: Offer) => void | Promise<unknown>;
}

/** What can be done with a message, over its corner: shown when it is pointed at or reached with the keyboard. */
export function MessageActions({ offers, onPick }: MessageActionsProps) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), SAID_FOR);
    return () => clearTimeout(timer);
  }, [copied]);
  return (
    <div className="acts">
      <div className="acts__box" role="group" aria-label="Message">
        {offers.map((offer) => {
          const { icon, name } = LOOKS[offer.kind];
          const done = offer.kind === "copy" && copied;
          return (
            <Button
              key={offer.kind}
              kind="icon"
              title={done ? "Copied" : name}
              onPress={async () => {
                await onPick(offer);
                if (offer.kind === "copy") setCopied(true);
              }}
            >
              <Icon name={done ? "check" : icon} />
            </Button>
          );
        })}
      </div>
    </div>
  );
}

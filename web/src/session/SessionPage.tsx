import * as api from "../api/client";
import type { Item } from "../api/types";
import type { Conversation } from "../app/useConversation";
import type { Keep } from "../care/SessionActs";
import { ItemPage } from "../item/ItemPage";
import { RunContext } from "../ui/CodeBlock";
import type { Shell } from "./useShell";

/** Props for {@link SessionPage}. */
export interface SessionPageProps {
  talk: Conversation;
  item: Item;
  /** The message to open it at: where the words looked for were found. */
  aim: { id: string; at: number } | null;
  /** Pictures are shown in the text, not only linked. */
  pictures: boolean;
  keep: Keep;
  shell: Shell;
  /** Gives its side back to the other one. Nothing when it is alone. */
  onClose?: () => void;
}

/** A session, or a work of the factory, over the line one writes in. */
export function SessionPage({ talk, item, aim, pictures, keep, shell, onClose }: SessionPageProps) {
  const { id } = item;
  // Shown first: it says by itself why a command cannot run there now.
  const run = (text: string): Promise<boolean> => {
    shell.openTerminal(id);
    return talk.act("terminal", { text });
  };
  // Nobody types in a work of the factory.
  const mine = !item.factory;
  return (
    <main className="app__main">
      <RunContext value={mine ? run : null}>
        <ItemPage
          key={id}
          item={item}
          aim={aim?.id === id ? aim : null}
          pictures={pictures}
          act={talk.act}
          fork={talk.fork}
          accept={talk.accept}
          begin={(other) => talk.attempt(() => api.act(other, "start"))}
          keep={keep}
          terminal={mine ? shell.terminal(id) : null}
          side={mine ? shell.side(id) : null}
          onClose={onClose}
        />
      </RunContext>
    </main>
  );
}

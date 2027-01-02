import type { Start } from "../api/client";
import type { Brain, ComposerState } from "../api/types";
import type { Conversation } from "../app/useConversation";
import type { NextFiling } from "../app/useFiling";
import type { NextHost } from "../app/useHost";
import { Composer } from "../composer/Composer";
import { Hint } from "../keys/Hint";

/** The line for a new request: nothing runs. */
const FRESH: ComposerState = {
  placeholder: "Say what you want",
  next: "",
  next_files: [],
  leave: "",
  can_hurry: false,
  waiting: [],
  can_stop: false,
  can_hand_over: true,
  wants_words: true,
  unfinished: "",
};

/** What a new request starts with. */
export interface NewRequest {
  start: Start;
  /** Who will put its files in its folder. */
  filing: NextFiling;
  /** Who will answer it, and with which model. */
  host: NextHost;
  brain: Brain | null;
}

/** Props for {@link SessionLine}. */
export interface SessionLineProps {
  talk: Conversation;
  fresh: NewRequest;
  /** There is another side. */
  two: boolean;
  onNew: () => void;
  onMove: (step: 1 | -1) => void;
  onKeys: () => void;
  /** Shows the terminal of a session, where a command waits for a password. */
  onTerminal: (of: string) => void;
}

/** The line one writes in, for a session or for a new request. */
export function SessionLine({ talk, fresh, two, onNew, onMove, onKeys, onTerminal }: SessionLineProps) {
  const { item, act, say } = talk;
  const { start, filing, host } = fresh;
  return (
    <footer className="app__foot">
      <Composer
        place={item?.id ?? "new"}
        side={talk.id ?? ""}
        here={{ id: item?.id ?? "", folder: item === null ? start.folder : "" }}
        state={item?.composer ?? FRESH}
        // One that brings its model starts with it: the menu would show another.
        brain={item !== null ? item.brain : host.host?.model ? null : fresh.brain}
        host={item === null ? host.host : item.host}
        onHost={(to) => (item === null ? host.choose(to) : act("settings", { agent: to.id }))}
        closed={item?.prepared != null}
        filing={item === null ? filing.picks : item.filing}
        onFiling={async (to) => (item === null ? filing.choose(to) : act("settings", { filing: to }))}
        leave={item?.leave ?? []}
        onLeave={(leave) => act("settings", { leave })}
        filesUrl={item?.files_url ?? ""}
        error={talk.error}
        detail={talk.detail}
        onMind={talk.think}
        onSend={async (text, files) => {
          const now = await say({ text, files, typed: true }, start);
          // A command that asks for a password is waited for there.
          if (now?.messages.at(-1)?.ran?.terminal === true) onTerminal(now.id);
          return now !== null;
        }}
        onStop={() => act("stop")}
        onUnsay={(at) => act("unsay", { at })}
        onHurry={(at) => act("hurry", at === undefined ? {} : { at })}
        onHandOver={async (text, files, flow) => (await say({ text, files, flow }, start)) !== null}
        onGoOn={() => act("start")}
        onGive={(file, into) => talk.give(file, start, into)}
        onNew={onNew}
        context={item?.context ?? null}
        onCompact={() => act("compact")}
        onMove={onMove}
      />
      <Hint session={item !== null} two={two} onKeys={onKeys} />
    </footer>
  );
}

import { Suspense, lazy } from "react";
import { terminalAddress } from "../api/client";
import type { Conversation } from "../app/useConversation";
import type { Shell } from "./useShell";

/** Read once it is wanted: it weighs as much as the rest of the page. */
const TerminalPane = lazy(() => import("../terminal/TerminalPane").then((all) => ({ default: all.TerminalPane })));
const ServerPane = lazy(() => import("../servers/ServerPane").then((all) => ({ default: all.ServerPane })));

/** What stands beside a session. Its preview and its files are drawn by its page, in the place left here. */
export function ShellPane({ id, talk, shell }: { id: string; talk: Conversation; shell: Shell }) {
  const { shown, hide, setSlot } = shell;
  if (shown.path !== null || shown.files) return <div ref={setSlot} className="app__aside" />;
  const server = talk.item?.servers?.list.find((one) => one.id === shown.server);
  return (
    <Suspense>
      {server === undefined ? (
        <TerminalPane address={terminalAddress(id)} asked={shown.asked} onEnd={hide} onClose={hide} />
      ) : (
        <ServerPane key={server.round} session={id} server={server} asked={shown.asked} onOrder={(order) => talk.act("servers", order)} onClose={hide} />
      )}
    </Suspense>
  );
}

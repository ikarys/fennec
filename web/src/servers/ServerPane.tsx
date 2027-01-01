import { outputAddress } from "../api/client";
import type { Server } from "../api/types";
import { TerminalPane } from "../terminal/TerminalPane";
import { Acts } from "../ui/Acts";
import { serverActs } from "./acts";
import { Where } from "./Where";

/** Props for {@link ServerPane}. */
export interface ServerPaneProps {
  session: string;
  server: Server;
  /** Another number: it was asked for again. */
  asked: number;
  /** Does something with it. */
  onOrder: (order: object) => Promise<unknown>;
  onClose: () => void;
}

/** What a server prints, beside the session. It stays once the server ended: that is when it is read. */
export function ServerPane({ session, server, asked, onOrder, onClose }: ServerPaneProps) {
  return (
    <TerminalPane
      title={server.name}
      about={<Where server={server} />}
      address={outputAddress(session, server.id)}
      asked={asked}
      tools={<Acts acts={serverActs(server, onOrder)} />}
      onEnd={() => undefined}
      onClose={onClose}
    />
  );
}

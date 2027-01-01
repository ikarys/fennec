import type { Server } from "../api/types";
import type { Act } from "../ui/Acts";

/** What starts and stops a server, as it stands now. */
export function serverActs({ id, press }: Server, onOrder: (order: object) => Promise<unknown>): Act[] {
  const order = (what: "start" | "stop") => () => void onOrder({ do: what, id });
  if (press === "start") return [{ icon: "play", label: "Start", onPress: order("start") }];
  const stop: Act = { icon: "stop", label: "Stop", removes: true, onPress: order("stop") };
  if (press === "wait") return [{ ...stop, held: "It is stopping" }];
  return [{ icon: "reload", label: "Restart", onPress: order("start") }, stop];
}

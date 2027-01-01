import * as api from "../api/client";
import type { Line, RowAct } from "../api/factory-types";
import { open, openFactory, openWork } from "../app/useAddress";
import type { IconName } from "../ui/Icon";

/** What each action is called, and how it is drawn. */
export const ROW_ACTS: Record<RowAct, { icon: IconName; label: string; danger?: boolean }> = {
  run: { icon: "play", label: "Run it now" },
  first: { icon: "send", label: "Do it first" },
  aside: { icon: "check", label: "Set aside: nothing more to do" },
  stop: { icon: "stop", label: "Stop", danger: true },
  remove: { icon: "drop", label: "Remove", danger: true },
  give: { icon: "agent", label: "Give it to someone" },
  edit: { icon: "edit", label: "Change the task" },
  drop: { icon: "drop", label: "Remove the task", danger: true },
};

/** What the actions of a work ask to the server. The ones of a task have their own words. */
const ASKED: Partial<Record<RowAct, (id: string) => Promise<unknown>>> = {
  stop: (id) => api.act(id, "stop"),
  aside: (id) => api.act(id, "discard", { done: true }),
  first: (id) => api.manage(`works/${id}/first`),
  remove: (id) => api.manage(`works/${id}/remove`),
  run: (id) => api.manage(`agents/${id}/run`),
};

/** Does something with a work, or with the agent that will wake up. */
export const actOnWork = async (act: RowAct, id: string): Promise<unknown> => ASKED[act]?.(id);

/** Opens what a line calls for: its session, its work, else the page of the task. */
export const openLine = (line: Line): void => {
  if (line.session) open(line.id);
  else if (line.opens) openWork(line.id);
  else openFactory(`task/${line.task}`);
};

import type { Sign } from "../api/types";
import { Icon } from "./Icon";
import type { IconName } from "./Icon";

/** How each state is drawn. */
const DRAWN: Record<Sign, IconName> = {
  question: "question",
  plan: "tasks",
  start: "play",
  decide: "files",
  stuck: "alert",
  work: "work",
  wait: "clock",
  done: "done",
  flag: "flag",
  stopped: "stop",
  answer: "talk",
  talk: "talk",
};

/** The drawing of a state, the same everywhere. */
export function StateIcon({ sign, label }: { sign: Sign; label?: string }) {
  return <Icon name={DRAWN[sign]} label={label} spins={sign === "work"} />;
}

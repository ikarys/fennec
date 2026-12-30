/** What the server sends about the factory. The rules behind each field live in `fennec-core`, never here. */

import type { Work } from "./step-types";
import type { Brain, Pick, Project, Sign, StepMark, Tone } from "./types";

/** Someone who takes part: an agent, or the user. */
export interface Face {
  id: string;
  name: string;
  role: string;
  /** Its portrait, "me" for the user, "" for somebody who left. */
  face: string;
  hue: number;
}

/** A step of a workflow, or one of its two ends. */
export interface Step {
  id: string;
  who: string;
  does: string;
  x: number;
  y: number;
  wide: number;
  tall: number;
  /** `null` for the two ends. */
  face: Face | null;
  /** Why it never runs, "" when it does. */
  loose: string;
  /** The steps it may hand its work to. */
  onward: string[];
  /** The steps it may send back what it refuses to. */
  back: string[];
  mark: StepMark | null;
}

/** What a link joins. `back` for what is refused. */
export interface Joined {
  from: string;
  to: string;
  back: boolean;
}

/** A link between two steps. */
export interface Link extends Joined {
  /** How many times a work went that way. */
  taken: number;
}

/** A whole workflow. */
export interface Canvas {
  steps: Step[];
  links: Link[];
}

/** What someone did when their turn came. */
export interface Turn {
  face: Face;
  ok: boolean;
  /** Who got it back, "" when it was handed on. */
  back: string;
  note: string;
  /** Seconds spent, 0 for the user. */
  took: number;
  /** What was done, with the last turn of who did it several times. */
  work: Work | null;
}

/** What a work of the factory shows besides what a session has. */
export interface Job {
  face: Face;
  /** The workflow it follows, "" for none. */
  flow: string;
  canvas: Canvas | null;
  trail: Turn[];
}

/** A teammate in the list. */
export interface Mate {
  face: Face;
  tone: Tone;
  paused: boolean;
  label: string;
}

/** A workflow in the list. */
export interface Route {
  id: string;
  name: string;
  tone: Tone;
  label: string;
}

/** What can be done from the line of a work. */
export type RowAct = "stop" | "first" | "remove" | "run" | "aside";

/** One work, or one wake-up to come. */
export interface Row {
  /** Its conversation, or the agent who will wake up. */
  id: string;
  opens: boolean;
  title: string;
  project: string;
  face: Face;
  flow: string;
  chain: { face: Face; mark: StepMark }[];
  sign: Sign | null;
  tone: Tone | null;
  label: string;
  /** Since when it runs, 0 when it does not. */
  since: number;
  /** When it changed last, 0 when that says nothing. */
  at: number;
  can: RowAct[];
}

/** Works at the same moment. */
export interface Lot {
  name: string;
  /** The user is expected there. */
  calls: boolean;
  rows: Row[];
}

/** Everything the user can set in an agent. */
export interface AgentSheet {
  id: string;
  name: string;
  role: string;
  face: string;
  hue: number;
  mission: string;
  done: string;
  check: string;
  on: boolean;
  /** Why it rests, when it stopped by itself. */
  why: string;
  hint: string;
  can_start: boolean;
  can_pause: boolean;
  flows: Pick[];
  wakes: Pick[];
  /** The models and the efforts there are. */
  brain: Brain;
  limits: Pick[];
  folders: Pick[];
  rights: Pick[];
  faces: string[];
}

/** What the user changes in an agent. What is absent stays as it is. */
export interface AgentChange {
  name?: string;
  role?: string;
  face?: string;
  mission?: string;
  done?: string;
  check?: string;
  wake?: string;
  projects?: string[];
  model?: string;
  effort?: string;
  limit?: number;
  write?: boolean;
  run?: boolean;
  commit?: boolean;
}

/** The page of a workflow. */
export interface FlowSheet {
  id: string;
  name: string;
  canvas: Canvas;
  /** Who can be given a step, the user last. */
  people: Face[];
}

/** Where a new step goes. */
export type Spot =
  | { at: "link"; from: string; to: string }
  | { at: "beside"; from: string; x: number; y: number }
  | { at: "after"; id: string }
  | { at: "free"; x: number; y: number }
  | { at: "last" };

/** One change of a workflow. */
export type FlowEdit =
  | { do: "rename"; name: string }
  | { do: "add"; who: string; spot: Spot }
  | { do: "set"; id: string; who: string; does: string }
  | { do: "move"; steps: { id: string; x: number; y: number }[] }
  | { do: "link"; from: string; to: string }
  | { do: "refuse"; from: string; to: string }
  | { do: "remove"; steps: string[]; links: Joined[] }
  | { do: "tidy" };

/** The line that gives work. */
export interface Give {
  hint: string;
  /** Why nothing can be given, "" when it can. */
  closed: string;
  to: { id: string; label: string; flow: boolean }[];
  /** The first one is the most likely. */
  projects: Project[];
}

/** Everything the screen of the factory shows. */
export interface Factory {
  halted: boolean;
  status: string;
  you: number;
  /** Nobody is there yet: a ready team can be hired. */
  blank: boolean;
  agents: Mate[];
  flows: Route[];
  /** The works of what is looked at. */
  lots: Lot[];
  agent: AgentSheet | null;
  flow: FlowSheet | null;
  give: Give;
}

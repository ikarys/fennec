/** What the server sends about the factory. The rules behind each field live in `fennec-core`, never here. */

import type { Work } from "./step-types";
import type { Brain, Pick, Project, Question, Sign, StepMark, Tone } from "./types";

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
  /** It is done once for each part. */
  each?: boolean;
  /** How many of the parts it is done for, "" when it is done once. */
  count: string;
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
  /** What the steps done several times are done for. */
  part: string;
}

/** What someone did when their turn came. */
export interface Turn {
  face: Face;
  /** The part it was for, "" for a step done once. */
  about: string;
  ok: boolean;
  /** Who got it back, "" when it was handed on. */
  back: string;
  note: string;
  /** Seconds spent, 0 for the user. */
  took: number;
  /** What was done, with the last turn of who did it several times. */
  work: Work | null;
}

/** What a work shows of the team that has it. */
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
export type RowAct = "stop" | "first" | "remove" | "run" | "aside" | "give" | "edit" | "drop";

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

/** A task, or a work without one. */
export interface Line extends Row {
  /** The task, "" for a work without one. */
  task: string;
  note: string;
  done: boolean;
  /** It calls the user. */
  calls: boolean;
  /** It is a session of the user. */
  session: boolean;
}

/** Lines together: a project, what agents do on their own, or what is done. */
export interface Shelf {
  key: string;
  name: string;
  calls: boolean;
  /** How much of it needs the user, in a few words. */
  sum: string;
  /** It starts folded. */
  folded: boolean;
  lines: Line[];
}

/** A line in the columns. */
export interface Card extends Line {
  /** The columns it can be dropped on. */
  to: string[];
}

/** A column of the board. */
export interface Pile {
  key: string;
  name: string;
  /** Its agents, to draw them. */
  takers: Face[];
  /** The ids of its takers, agents and workflows, for one the user added. */
  picks: string[];
  /** The user added it. */
  own: boolean;
  /** What is dropped there is given to someone the user picks. */
  asks: boolean;
  calls: boolean;
  /** What it says when it is empty. */
  hint: string;
  cards: Card[];
}

/** The board in columns. */
export interface Kanban {
  columns: Pile[];
  /** Which project is shown. */
  projects: Pick[];
}

/** The page of a task. */
export interface TaskSheet {
  id: string;
  title: string;
  note: string;
  folder: string;
  /** It can be given to someone, or go to another project. */
  movable: boolean;
  done: boolean;
  line: Line;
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
  /** What it can be allowed when it works alone. */
  alone: Pick[];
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
  /** What a step may be done for: "chapter". "" when nobody said it. */
  part: string;
  /** What to settle with the user before the plan. */
  settle: string;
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
  | { do: "each"; id: string; each: boolean }
  | { do: "frame"; part: string; settle: string }
  | { do: "move"; steps: { id: string; x: number; y: number }[] }
  | { do: "link"; from: string; to: string }
  | { do: "refuse"; from: string; to: string }
  | { do: "remove"; steps: string[]; links: Joined[] }
  | { do: "tidy" };

/** Who can take a work. */
export interface Target {
  /** An agent, a workflow, `session`, or "" for nobody yet. */
  id: string;
  label: string;
  /** A role, or how many steps. */
  about: string;
  /** What giving it does, on the button. */
  act: string;
  /** What happens then, in a sentence. */
  then: string;
  kind: "later" | "session" | "agent" | "flow";
  /** Its portrait, for an agent. */
  face: Face | null;
}

/** The line that gives work. */
export interface Give {
  hint: string;
  /** Why nothing can be given, "" when it can. */
  closed: string;
  to: Target[];
  /** The first one is the most likely. */
  projects: Project[];
}

/** What a text would add if it was split in tasks. */
export interface Listing {
  /** What splitting it does, "" when it is not a list. */
  act: string;
  /** The title of each task. */
  titles: string[];
  /** What is left out, "" for nothing. */
  left: string;
}

/** A task made ready for an agent: what would take the place of its words. */
export interface Refined {
  title: string;
  note: string;
  /** What only the user can settle. */
  questions: Question[];
  /** What to know before giving it, "" for nothing. */
  remark: string;
}

/** What changes in a task. What is absent stays. */
export interface TaskChange {
  title?: string;
  note?: string;
  project?: string;
  /** What the user settled: it ends the note. */
  settled?: { q: string; answer: string }[];
}

/** Everything the screen of the factory shows. */
export interface Factory {
  halted: boolean;
  /** How many works can be under way at once. */
  at_once: Pick[];
  status: string;
  you: number;
  /** Nobody is there yet: a ready team can be hired. */
  blank: boolean;
  agents: Mate[];
  flows: Route[];
  /** The works of the agent or the workflow looked at. */
  lots: Lot[];
  /** The tasks by project. Empty in columns, and when something is looked at. */
  board: Shelf[];
  /** The same in columns, when asked for. */
  kanban: Kanban | null;
  task: TaskSheet | null;
  agent: AgentSheet | null;
  flow: FlowSheet | null;
  give: Give;
}

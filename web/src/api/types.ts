/** What the server sends. The rules behind each field live in `fennec-core`, never here. */

/** How a state calls the user. */
export type Tone = "needs" | "bad" | "running" | "calm";

/** Where a conversation stands. */
export interface Standing {
  bucket: "needs" | "running" | "finished" | "chat";
  tone: Tone;
  label: string;
  badge: string;
}

/** A folder conversations work in. */
export interface Project {
  key: string;
  /** Where a new request of this project works, "" for nowhere. */
  folder: string;
  label: string;
  needs: number;
}

/** One line of the queue. */
export interface Entry {
  id: string;
  title: string;
  project: string;
  standing: Standing;
  hint: string;
  count: string;
  meta: string;
  updated: number;
}

/** Conversations that ask the same of the user. */
export interface Group {
  bucket: Standing["bucket"];
  label: string;
  items: Entry[];
}

/** The whole queue. */
export interface Queue {
  projects: Project[];
  groups: Group[];
  summary: string;
  running: Entry | null;
}

/** A ready answer. */
export interface Choice {
  label: string;
  why: string;
}

/** Something only the user can settle. */
export interface Question {
  tag: string;
  q: string;
  why: string;
  options: Choice[];
  picture: string;
}

/** Where a task stands. */
export type TaskStatus = "todo" | "doing" | "done" | "blocked" | "failed" | "dropped";

/** One task of a plan. */
export interface Task {
  id: string;
  title: string;
  proof: string;
  summary: string;
  status: TaskStatus;
}

/** A plan. */
export interface Frame {
  goal: string;
  proof: string;
  check: string;
  limits: string[];
  tasks: Task[];
}

/** How a step is drawn. */
export type StepMark = "todo" | "now" | "done" | "needs" | "bad";

/** How far a work is. */
export interface Progress {
  marks: StepMark[];
  text: string;
  tasks: Task[];
  current: number | null;
  under_way: boolean;
}

/** One line of proof. */
export interface Proof {
  trust: "verified" | "judged" | "failed";
  label: string;
  text: string;
  command: string;
}

/** The page the user comes back to. */
export interface Report {
  heading: string;
  options: Choice[];
  picture: string;
  done: string[];
  proof: Proof[];
  evidence_label: string;
  evidence: string;
  went_wrong: boolean;
  removed: string[] | null;
  choices_label: string;
  choices: string[];
  list_changes: string[];
}

/** What stands now and what is asked of the user. */
export type Sheet =
  | { kind: "plan"; frame: Frame; proves_nothing: boolean }
  | { kind: "work"; progress: Progress; now: { title: string; gives: string; step: string }; started: number }
  | { kind: "report"; progress: Progress; report: Report; started: number; ended: number };

/** One entry of the log. */
export interface Message {
  role: "user" | "agent" | "system";
  text: string;
  steps: string[];
  at: number;
}

/** A changed file, or a folder (`kind` null) that holds some. */
export interface TreeNode {
  name: string;
  path: string;
  kind: "added" | "modified" | "deleted" | null;
  added: number;
  removed: number;
  files: number;
  children: TreeNode[];
}

/** The files that wait for the user, and the commit they would make. */
export interface Approval {
  place: { folder: string; git: { branch: string; refusal: string } | null };
  tree: TreeNode[];
  count: number;
  open: boolean;
  later: boolean;
  unproved: boolean;
  analysis: string;
  message: string;
  auto_commit: boolean;
}

/** The line one writes in. */
export interface ComposerState {
  target: string;
  placeholder: string;
  leave: string;
  can_send: boolean;
  can_stop: boolean;
  can_hand_over: boolean;
}

/** Something the agent made, to look at beside the conversation. */
export interface Page {
  path: string;
  kind: "app" | "page" | "text" | "picture";
  fresh: boolean;
  url: string;
}

/** Everything the page of a conversation shows. */
export interface Item {
  id: string;
  title: string;
  project: Project;
  phase: string;
  updated: number;
  standing: Standing;
  meta: string;
  activity: { plain: string; raw: string } | null;
  questions: Question[];
  sheet: Sheet | null;
  sheet_at: number | null;
  log_folded: boolean;
  messages: Message[];
  approval: Approval | null;
  composer: ComposerState;
  usage: { input: number; output: number; context: number } | null;
  pages: Page[];
  files_url: string;
  pages_at: number;
}

/** What came of an approval. */
export interface Accepted {
  applied: string[];
  conflicts: string[];
  commit: string | null;
  commit_error: string;
  said: string;
}

/** A piece of a Markdown file, with what happened to it. */
export interface Passage {
  mark: "same" | "new" | "gone";
  text: string;
}

/** Folders to pick from. Paths are seen from home. */
export interface Folders {
  path: string;
  parent: string | null;
  exact: boolean;
  folders: { name: string; path: string }[];
}

/** What answers at the model address. */
export interface ModelStatus {
  model: string;
  served: string[];
  context: number;
  reachable: boolean;
}

/** What one or several processes cost. */
export interface Load {
  cpu_percent: number;
  memory_mb: number;
  processes: number;
}

/** One graphics card. */
export interface Gpu {
  name: string;
  percent: number;
  memory_mb: number;
  memory_total_mb: number;
}

/** One reading of the machine. */
export interface Sample {
  at: number;
  fennec: Load;
  engine: Load;
  memory_used_mb: number;
  memory_total_mb: number;
  gpus: Gpu[];
}

/** Where the time goes. */
export interface Timing {
  name: string;
  count: number;
  total_ms: number;
  mean_ms: number;
  max_ms: number;
}

/** What Fennec costs. */
export interface Profile {
  samples: Sample[];
  timings: Timing[];
}

/** A conversation changed; `call` when it wants the user back. */
export interface Change {
  id?: string;
  call?: { title: string; body: string };
}

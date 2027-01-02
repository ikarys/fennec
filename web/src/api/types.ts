/** What the server sends. The rules behind each field live in `fennec-core`, never here. */

import type { Face, Job } from "./factory-types";
import type { Doings, Work } from "./step-types";

/** How a state calls the user. */
export type Tone = "needs" | "bad" | "running" | "new" | "calm";

/** The drawing of a state. */
export type Sign = "question" | "plan" | "start" | "decide" | "stuck" | "work" | "wait" | "done" | "flag" | "stopped" | "answer" | "talk";

/** Where a conversation stands. */
export interface Standing {
  bucket: "needs" | "running" | "finished" | "chat";
  tone: Tone;
  sign: Sign;
  label: string;
  badge: string;
}

/** What tells a project from its neighbours: a drawing of `ui/signs.svg` and a colour. */
export interface Mark {
  sign: string;
  hue: "teal" | "pink" | "violet" | "blue";
}

/** A folder conversations work in. */
export interface Project {
  key: string;
  /** Where a new request of this project works, "" for nowhere. */
  folder: string;
  label: string;
  mark: Mark;
}

/** How to start a server from the folder of a project. */
export interface Recipe {
  name: string;
  command: string;
  /** The folder it starts in, from the one of the project, "" for that one. */
  inside: string;
  /** `null` when its address is read in what it prints. */
  port: number | null;
}

/** A server of a project. */
export interface Server extends Recipe {
  id: number;
  /** What its button does now. */
  press: "start" | "stop" | "wait";
  /** Where it stands, in words, "" when it is off. */
  note: string;
  tone: Tone;
  /** Where it answers, "" when nobody knows it. */
  address: string;
  /** Another number is another output. 0 when there is nothing to read. */
  round: number;
}

/** One line of the tree. */
export interface Entry {
  id: string;
  title: string;
  project: string;
  standing: Standing;
  hint: string;
  count: string;
  meta: string;
  updated: number;
  /** Where the words the user looks for are, when they are in a message. */
  found: Found | null;
  care: Care;
}

/** Where a session stands for who puts things in order. */
export interface Care {
  archived: boolean;
  /** Why it can be neither archived nor deleted now, "" when it can. */
  held: string;
  /** What goes with it when it is deleted. */
  loss: string;
}

/** A word in a message. */
export interface Found {
  /** The time of the message: it names it. */
  at: number;
  before: string;
  word: string;
  after: string;
}

/** What is inside a branch, to say it when it is folded. */
export interface Holds {
  all: number;
  you: number;
  working: number;
  /** Answers the user has not seen. */
  unseen: number;
}

/** A session and the ones under it. */
export interface Stem extends Entry {
  /** What is under it, without it. */
  holds: Holds;
  under: Entry[];
  /** Nothing happened there for a while, and nothing calls. */
  older: boolean;
}

/** A group the user made in a project. */
export interface Group {
  name: string;
  holds: Holds;
  sessions: Stem[];
}

/** What gives a part of what was spent its colour. */
export type SpentKind = "sessions" | "factory" | "you" | "cached" | "read" | "written";

/** One thing that was spent, and what it is made of. */
export interface Count {
  name: string;
  icon: "clock" | "layers";
  total: string;
  parts: { kind: SpentKind; name: string; amount: string; /** In hundredths. */ width: number }[];
}

/** What a project took since it is there, whatever became of its sessions. */
export interface Spent {
  /** Time, then tokens: only what is known. Empty before anything was spent. */
  counts: Count[];
  foot: string;
}

/** What is looked at in the insight. What is absent is up to the server. */
export interface InsightLook {
  period?: string;
  project?: string;
}

/** A count over a period, with a bar for each day or month. */
export interface Chart extends Count {
  /** What the highest bar comes to, and what they are drawn up to when that one is cut. */
  scale: string;
  /** The oldest first. Each `height` is in hundredths of what they are drawn up to, from the bottom. */
  bars: { /** "" when there is no room. */ label: string; title: string; /** It goes on over what is drawn. */ cut: boolean; parts: { kind: SpentKind; height: number }[] }[];
}

/** What was spent by project, or by model. */
export interface SpentTable {
  name: string;
  /** A row can be looked at alone. */
  opens: boolean;
  rows: { key: string; name: string; with: string; time: string; read: string; cached: string; written: string }[];
}

/** What all the projects took over a period. */
export interface Insight {
  periods: Pick[];
  projects: Pick[];
  charts: Chart[];
  tables: SpentTable[];
  /** Why there is nothing, "" when there is something. */
  empty: string;
}

/** A project and what is under it. */
export interface Branch extends Project {
  pinned: boolean;
  /** It was put away, with its sessions. */
  archived: boolean;
  /** Why it can be neither put away nor removed now, "" when it can, and what goes with it when it is removed. */
  leaving: { held: string; loss: string };
  holds: Holds;
  spent: Spent;
  groups: Group[];
  /** In no group. */
  sessions: Stem[];
}

/** A folder to start from again. */
export interface Recent extends Project {
  /** Where it is, as the user reads it. */
  path: string;
  /** When something was last said there. */
  at: number;
}

/** Every session, under its project. */
export interface Tree {
  projects: Branch[];
  /** Only what the user looks for is there: nothing stays folded. */
  narrowed: boolean;
  /** What to say when there is nothing to show, "" otherwise. */
  empty: string;
  you: number;
  working: number;
  /** The sessions that wait for the user, the most pressing first: five at most. */
  waiting: Entry[];
  /** The other ones, the ones being worked on first, then the last to speak. */
  lately: Entry[];
  /** The folders where something was said last: five at most. */
  recent: Recent[];
  /** The session whose app runs. */
  serving: string | null;
  /** Works of the factory that wait for the user. */
  works: number;
}

/** What the user looks for in the tree. */
export interface Search {
  find: string;
  only: "you" | "working" | "archived" | null;
}

/** A ready answer. */
export interface Choice {
  label: string;
  why: string;
  /** A sketch of what this answer gives, as a path in the folder. */
  picture?: string;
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
  /** What everyone who works on it must know, "" for nothing. */
  brief: string;
  proof: string;
  check: string;
  limits: string[];
  tasks: Task[];
}

/** How a step is drawn. */
export type StepMark = "todo" | "now" | "done" | "needs" | "bad";

/** A task of a work, with what was done for it. */
export interface DoneTask extends Task {
  /** `null` before anything. */
  work: Work | null;
  /** Who it goes through, in a team. */
  hands: Hand[];
  /** How many times it was sent back. */
  back: number;
  /** The one it waits for, when that one cannot go on. "" otherwise. */
  after: string;
  /** What it gave, to look at. */
  shows: Sight | null;
}

/** Someone a work goes through, and how far their part is. */
export interface Hand {
  face: Face;
  mark: StepMark;
}

/** A file that shows what somebody made. */
export interface Sight {
  path: string;
  picture: boolean;
}

/** How far a work is. */
export interface Progress {
  marks: StepMark[];
  text: string;
  tasks: DoneTask[];
  /** What was done for a work in one piece. */
  work: Work | null;
  current: number | null;
  under_way: boolean;
  /** Its list is worth reading with the result: something in it did not go to its end. */
  lists: boolean;
}

/** The result of a team, to keep or to send parts of it back. */
export interface Board {
  heading: string;
  /** Why the team stopped there, "" at its end. */
  asks: string;
  /** A single one without an id for a work in one piece. */
  pieces: BoardPiece[];
  /** All of them are pictures. */
  pictures: boolean;
  /** The picture they were all made from. */
  reference: Sight | null;
  /** What a piece is called, "" for a work in one piece. */
  unit: string;
  /** What happens once what was sent back is done, "" for nothing. */
  then: string;
  /** What pressing yes says. */
  keep: string;
}

/** A piece of the result. */
export interface BoardPiece {
  id: string;
  title: string;
  note: string;
  done: boolean;
  shows: Sight | null;
}

/** The team that will do a plan. */
export interface Crew {
  flow: string;
  /** How many parts, and whether they need each other. "" for a work in one piece. */
  parts: string;
  /** Who works, the first first. `times` is 0 for a step done once. */
  legs: { times: number; hands: { face: Face; does: string }[] }[];
}

/** Who a session can hand its work to. */
export interface Launch {
  flows: Way[];
  /** Those that can be added at once. */
  ready: Way[];
}

/** A workflow of that menu. */
export interface Way {
  id: string;
  name: string;
  about: string;
}

/** Who one can talk to in a session. */
export interface Hosts {
  /** The agent of the session, and those that come with Fennec. */
  ready: Host[];
  team: Host[];
}

/** Someone to talk to. */
export interface Host {
  /** "" for the agent of the session. */
  id: string;
  name: string;
  about: string;
  face: string;
  hue: number;
  /** The model it brings, "" for the one of the session. */
  model: string;
  on: boolean;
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
  | { kind: "work"; frame: Frame; progress: Progress; now: { title: string; gives: string; step: string }; started: number }
  | { kind: "report"; frame: Frame; progress: Progress; board: Board | null; report: Report; started: number; ended: number };

/** Something to do with a message. */
export interface Offer {
  kind: "copy" | "keep" | "fork" | "edit" | "replay" | "plan" | "ask_first" | "see" | "restore";
  /** What it costs, to read before. "" when nothing is lost. */
  warning: string;
}

/** A part of what the model got: words of the user, or of the file of a command. */
export interface Piece {
  text: string;
  typed: boolean;
}

/** One entry of the log. */
export interface Handed {
  /** Where it is kept: it names the file in what is sent. */
  path: string;
  name: string;
  kind: "picture" | "file";
}

/** A fact the agent proposes to keep for the next sessions. Nothing is kept before the user says so. */
export interface Keep {
  /** Where it would go, to be sent back. */
  place: string;
  /** The same, in words. */
  label: string;
  text: string;
  kept: boolean;
}

/** One message of the log. */
export interface Message {
  role: "user" | "agent" | "system";
  /** Who answered, `null` for the agent of the session. */
  by: { name: string; face: string; hue: number } | null;
  text: string;
  /** What a program said of what went wrong, "" when the text holds it all. */
  detail: string;
  /** The files the user handed with it. */
  files: Handed[];
  /** How it starts when it calls a command, like `/fix`. "" when it does not. */
  command: string;
  /** What the model got in its place. Empty when it got the same. */
  prompt: Piece[];
  /** What was done before saying it, `null` when it only spoke. */
  work: Work | null;
  /** How long it took, and how fast the model wrote on average. "" when it is not known. */
  time: string;
  speed: string;
  /** When it was said. It names the message in what is asked. */
  at: number;
  /** It says what went wrong. */
  failed: boolean;
  /** It says that the conversation was summed up. */
  summed: boolean;
  /** What to know of it, "" for nothing. */
  note: string;
  offers: Offer[];
  /** What it proposes to keep. */
  keeps: Keep[];
  /** What came of it, when it is a command the user ran: the text is the command. */
  ran?: Ran;
}

/** A command the user ran on their machine. */
export interface Ran {
  /** What it printed, the end of it when it is long. */
  output: string;
  /** Where it ran, and what was not there. */
  place: string;
  /** How it ended, "" while it runs. */
  end: string;
  failed: boolean;
  /** It is in the terminal: that is where to look. */
  terminal: boolean;
}

/** A changed file, or a folder (`kind` null) that holds some. */
export interface TreeNode {
  name: string;
  path: string;
  kind: "added" | "modified" | "deleted" | null;
  added: number;
  removed: number;
  /** Where the user stands with a file: `null` when they never opened it. */
  seen: "read" | "changed" | null;
  /** It goes, and nothing could give it back. */
  lost: boolean;
  files: number;
  /** It starts folded. */
  folded: boolean;
  children: TreeNode[];
}

/** What changed in a file that waits. */
export interface OpenedFile {
  diff: string;
  /** From when on it can be shown. Empty when there is no choice. */
  since: Pick[];
}

/** The files that wait for the user, and the commit they would make. */
export interface Approval {
  place: { folder: string; git: { branch: string; refusal: string } | null };
  tree: TreeNode[];
  count: number;
  open: boolean;
  /** It is put in front of the user now. */
  asks: boolean;
  /** One line is enough to ask. */
  brief: boolean;
  later: boolean;
  /** Why they cannot all go there before the user's own changes are brought in, "" when they can. */
  behind: string;
  /** The files to delete that nothing could give back: left out until the user ticks them. */
  lost: string[];
  /** The same, in words, "" for none. */
  loss: string;
  unproved: boolean;
  analysis: string;
  message: string;
  /** `null` when it is not offered. */
  auto_commit: boolean | null;
}

/** A message that waits to be read. */
export interface Waiting {
  text: string;
  files: Handed[];
  /** When it was said. It names the message in what is asked. */
  at: number;
  /** When it will be read. */
  when: string;
  /** What runs can be stopped to send it at once. */
  can_hurry: boolean;
}

/** The line one writes in. */
export interface ComposerState {
  placeholder: string;
  next: string;
  next_files: Handed[];
  leave: string;
  /** The step of a work can be stopped for the notes left to it. */
  can_hurry: boolean;
  /** What was said while it works, and not read yet. */
  waiting: Waiting[];
  can_stop: boolean;
  can_hand_over: boolean;
  /** Nothing was said yet: it is handed over with words, or not at all. */
  wants_words: boolean;
  /** The workflow of a team that was stopped, and can go on. "" for none. */
  unfinished: string;
}

/** Something the agent made, to look at. */
export interface Page {
  path: string;
  kind: "app" | "board" | "page" | "text" | "picture";
  at: number;
  url: string;
  /** What deleting it does, "" when it cannot be. */
  loss: string;
  /** The screens of a mock-up, `null` for the rest. */
  board: Mockup | null;
}

/** A screen of a mock-up, at its place. */
export interface Screen {
  path: string;
  name: string;
  url: string;
  /** Changes with what it is made of. */
  at: number;
  x: number;
  y: number;
  wide: number;
  tall: number;
}

/** The screens of a mock-up, side by side. */
export interface Mockup {
  name: string;
  /** The names of its rows, each above its screens. */
  rows: { name: string; y: number }[];
  screens: Screen[];
}

/** Where the app of a conversation stands. */
export interface AppView {
  /** `off`: opening its page starts it. `stopped`: only the user starts it again. */
  state: "off" | "running" | "stopped";
  port: number;
  output: string;
}

/** A part of the page of a conversation. */
export type Part = "now" | "preview" | "files" | "tasks" | "workflow" | "log";

/** What opens a part. */
export interface Tab {
  part: Part;
  label: string;
  count: number | null;
  /** It waits for the word of the user. */
  calls: boolean;
}

/** What a session starts from, when another one prepared it. */
export interface Prepared {
  request: string;
  /** What the other session learned that matters for it. */
  knows: string[];
  /** The session that prepared it. */
  from: string;
  from_title: string;
}

/** Something to choose. */
export interface Pick {
  value: string;
  label: string;
  on: boolean;
  off_limits: boolean;
}

/** Who can answer: the agents, the models of the chosen one, and how long its model thinks. */
export interface Brain {
  /** What is chosen, in one line. "" when nothing answers. */
  told: string;
  /** Each one by the model it starts with. Empty when there is only Fennec. */
  agents: Pick[];
  models: Pick[];
  /** Empty when it has no such setting. */
  efforts: Pick[];
  /** What using it does to the machine, "" for nothing. */
  note: string;
}

/** Another model, another effort. What is absent stays as it is. */
export interface MindChange {
  model?: string;
  effort?: string;
}

/** What picking a line of the commands does. */
export type CommandAct = { do: "write"; text: string } | { do: "model"; model: string } | { do: "new" } | { do: "compact" };

/** A line of the commands. Its name comes in three parts, to show the one that was typed. */
export interface CommandChoice {
  before: string;
  word: string;
  after: string;
  /** What it does. */
  what: string;
  /** Where it comes from. */
  from: string;
  act: CommandAct;
}

/** What a command expects after its name. */
export interface ExpectedCommand {
  usage: string;
  what: string;
  /** Where its file is. */
  path: string;
  /** What the file says. */
  text: string;
}

/** What can be called for what is typed. */
export interface CommandMenu {
  /** The best first. */
  picks: CommandChoice[];
  /** The command whose name is written in full. */
  command: ExpectedCommand | null;
  /** The first word of the line when it is more than words for the agent, "" otherwise. */
  called: string;
}

/** A command to keep. */
export interface NewCommand {
  name: string;
  what: string;
  text: string;
  /** Where it can be called. */
  scope: "project" | "user";
}

/** A session another one can be under. */
export interface Head {
  id: string;
  title: string;
}

/** Everything the page of a conversation shows. */
export interface Item {
  id: string;
  title: string;
  project: Project;
  /** The group it is in, "" for none. */
  group: string;
  /** The groups of its project. */
  groups: string[];
  /** It is the work of a task that is still to be ticked. */
  has_task: boolean;
  /** The session it is under, "" for none. */
  above: string;
  /** The sessions it can be under. */
  heads: Head[];
  /** The instructions of its project its agent follows. */
  guide: { path: string; note: string } | null;
  /** `null` for a work of the factory: each agent has its own. */
  brain: Brain | null;
  /** Who answers, `null` while it works: that is not chosen then. */
  host: Host | null;
  /** Who can put its files in its folder. Empty when there is nothing to choose. */
  filing: Pick[];
  /** The files that wait would go at once, were it no longer to ask. */
  can_always: boolean;
  /** Who gives the word for its commands. Empty while it is the user, each time. */
  leave: Pick[];
  phase: string;
  updated: number;
  standing: Standing;
  /** It answered since the user last looked. */
  unseen: boolean;
  meta: string;
  tabs: Tab[];
  /** The part to open first. What is asked of the user is at its end. */
  front: Part;
  /** Set while it waits for the user to start it. */
  prepared: Prepared | null;
  /** The last session it prepared that waits to be started. */
  beside: { id: string; title: string; group: string } | null;
  activity: { plain: string; raw: string } | null;
  /** What its agent does now, `null` when it does nothing. */
  live: Doings | null;
  questions: Question[];
  sheet: Sheet | null;
  /** The start of its last answer, for who looks at another part than the log. */
  reply: string | null;
  messages: Message[];
  approval: Approval | null;
  /** What went in the folder already, the newest first. */
  filed: Filed[];
  composer: ComposerState;
  /** How full its model is, `null` before its first answer. */
  context: Gauge | null;
  pages: Page[];
  app: AppView | null;
  /** The servers of its project, `null` without a folder. */
  servers: { list: Server[]; tone: Tone } | null;
  files_url: string;
  pages_at: number;
  /** The factory has it: nobody types in it. */
  factory: boolean;
  /** Set when a team works on it. */
  job: Job | null;
  /** The team that will do its plan, when it follows a workflow. */
  crew: Crew | null;
  /** `null` for a work of the factory. */
  care: Care | null;
}

/** How full the model of a conversation is, in one line. */
export interface Gauge {
  /** "159k of 200k", or "12k" when nobody knows how much it can hold. */
  held: string;
  /** In hundredths of what it can hold: what is used, and where it sums up. */
  level: { used: number; tight: number; is_tight: boolean } | null;
  /** It is being summed up. */
  sums_up: boolean;
  /** Tokens read and written since the start, and the share the model server had not to read again when it says it. */
  cost: string;
}

/** What fills the model of a conversation. */
export interface Makeup {
  held: string;
  of: string;
  /** The largest first. */
  rows: ContextRow[];
  /** Why it cannot be summed up now, "" when it can. */
  blocked: string;
  foot: string;
}

/** One part of what fills a model, or a piece of one. */
export interface ContextRow {
  name: string;
  /** How many there are, "" when that says nothing. */
  count: string;
  size: string;
  share: string;
  /** In hundredths of the longest bar. */
  width: number;
  /** It is what is left. */
  free: boolean;
  rows: ContextRow[];
}

/** What the user says of a line that changed. */
export interface Remark {
  path: string;
  line: number;
  /** The agent took this line away. */
  gone: boolean;
  code: string;
  text: string;
}

/** Files that went in the folder together. */
export interface Filed {
  id: string;
  title: string;
  /** The commit and its branch, "" without one. */
  place: string;
  tree: TreeNode[];
  /** The command that sends its commit away, "" when there is nothing to send. */
  push: string;
  can_undo: boolean;
  undone: boolean;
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

/** A folder the user can go to. Its path is seen from home. */
export interface Folder {
  name: string;
  path: string;
}

/** Folders to pick from. */
export interface Folders {
  path: string;
  parent: string | null;
  exact: boolean;
  /** The name that no folder has yet, as it was typed. */
  unfinished: string;
  /** Where to start from: the home, and the disks of Windows. `here` is the one the folder is in. */
  places: (Folder & { here: boolean })[];
  /** From the place down to the folder itself. */
  trail: Folder[];
  folders: Folder[];
}

/** What answers at the model address. */
export interface ModelStatus {
  model: string;
  served: string[];
  /** `null` when its server does not say. */
  context: number | null;
  /** From this many tokens on, it starts to forget. */
  tight: number | null;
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

/** A conversation changed; `call` when it wants the user back. With `live`, only what its agent does changed. */
export interface Change {
  id?: string;
  call?: { title: string; body: string };
  live?: Doings;
}

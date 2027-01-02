import type { AgentSheet, Card, Face, Factory, FlowSheet, Line, Pile, Row, Step, TaskSheet } from "./api/factory-types";
import type { WorkRow } from "./api/step-types";
import type { Keep } from "./care/SessionActs";
import type { Brain, Branch, Care, Entry, Folders, Host, Item, Page, Standing, Stem, Tree } from "./api/types";

const standing: Standing = { bucket: "finished", tone: "calm", sign: "done", label: "Finished", badge: "Finished" };

/** A session at rest. */
const care: Care = { archived: false, held: "", loss: "All that was said in it goes." };

/** Puts sessions in order, for who does not look at it. */
export const keep: Keep = {
  archive: async () => undefined,
  remove: async () => undefined,
  rename: async () => undefined,
};

/** The agent of a session, as the page shows it. */
export const build: Host = { id: "", name: "Build", about: "does what you ask", face: "fox", hue: 4, model: "", on: true };

/** Two models, the second one loaded. */
export const brain: Brain = {
  told: "Qwen4",
  agents: [],
  models: [
    { value: "glimmer", label: "Glimmer", on: false, off_limits: false },
    { value: "qwen", label: "Qwen4", on: true, off_limits: false },
  ],
  efforts: [{ value: "high", label: "high", on: true, off_limits: false }],
  note: "",
};

/** The folders of a home with a disk beside it: only what matters there is given. */
export const makeFolders = (changes: Partial<Folders> = {}): Folders => ({
  path: "",
  parent: null,
  exact: true,
  unfinished: "",
  places: [
    { name: "Home", path: "", here: true },
    { name: "C:", path: "/mnt/c", here: false },
  ],
  trail: [],
  folders: [],
  ...changes,
});

/** A conversation for a test: only what matters there is given. */
export const makeItem = (changes: Partial<Item> = {}): Item => ({
  id: "c_0a",
  title: "The site",
  project: { key: "/home/me/shop", folder: "/home/me/shop", label: "shop", mark: { sign: "parrot", hue: "pink" } },
  group: "",
  groups: [],
  has_task: false,
  above: "",
  heads: [],
  guide: null,
  brain: null,
  host: null,
  filing: [],
  can_always: false,
  leave: [],
  phase: "chat",
  updated: 1,
  standing,
  unseen: false,
  meta: "shop",
  activity: null,
  live: null,
  questions: [],
  sheet: null,
  tabs: [{ part: "log", label: "Chat", count: null, calls: false }],
  front: "log",
  prepared: null,
  beside: null,
  reply: null,
  messages: [],
  approval: null,
  filed: [],
  composer: { placeholder: "", next: "", next_files: [], leave: "", can_hurry: false, waiting: [], can_stop: false, can_hand_over: false, wants_words: false, unfinished: "" },
  context: null,
  pages: [],
  app: null,
  servers: null,
  files_url: "http://0a.localhost/",
  pages_at: 0,
  factory: false,
  job: null,
  crew: null,
  care,
  ...changes,
});

/** A step that is over, with a detail to open. */
export const makeLine = (changes: Partial<WorkRow & { row: "step" }> = {}): WorkRow => ({
  row: "step",
  id: 1,
  kind: "run",
  state: "done",
  what: "Ran",
  on: "make",
  gives: [],
  time: "1.2 s",
  since: 0,
  open: false,
  printed: "",
  ...changes,
});

/** Something the agent made. */
export const makePage = (path: string): Page => ({
  path,
  kind: "page",
  at: 1,
  url: `http://0a.localhost/${path}`,
  loss: "It goes from the copy of the agent.",
  board: null,
});

/** A mock-up with these screens, by the name of their files. */
export const makeBoard = (...names: string[]): Page => ({
  ...makePage(".fennec/mockups/shop"),
  kind: "board",
  url: "",
  board: {
    name: "Shop",
    rows: [{ name: "Dark", y: 0 }],
    screens: names.map((name, at) => {
      const { path, url } = makePage(`.fennec/mockups/shop/${name}.html`);
      return { path, url, name, at: 1, x: at * 510, y: 140, wide: 390, tall: 844 };
    }),
  },
});

/** A line of the tree. */
export const makeEntry = (id: string, changes: Partial<Entry> = {}): Entry => ({
  id,
  title: `Title of ${id}`,
  project: "shop",
  standing,
  hint: "",
  count: "",
  meta: "shop",
  updated: 1,
  found: null,
  care,
  ...changes,
});

/** What is inside a branch. */
const holds = (all: number): Branch["holds"] => ({ all, you: 0, working: 0, unseen: 0 });

/** A session with others under it. */
export const makeStem = (entry: Entry, under: Entry[] = [], changes: Partial<Branch["holds"]> = {}): Stem => ({
  ...entry,
  holds: { ...holds(under.length), ...changes },
  under,
  older: false,
});

/** A project with its sessions, and one group when it is named. */
export const makeBranch = (label: string, sessions: (Entry | Stem)[], group = "", inside: Entry[] = []): Branch => ({
  key: `/home/me/${label}`,
  folder: `/home/me/${label}`,
  label,
  mark: { sign: "cactus", hue: "teal" },
  pinned: false,
  archived: false,
  leaving: { held: "", loss: "It goes with its sessions." },
  holds: holds(sessions.length + inside.length),
  spent: { counts: [], foot: "" },
  groups: group === "" ? [] : [{ name: group, holds: holds(inside.length), sessions: inside.map((entry) => makeStem(entry)) }],
  sessions: sessions.map((one) => ("under" in one ? one : makeStem(one))),
});

/** A tree of these projects. */
export const makeTree = (projects: Branch[], changes: Partial<Tree> = {}): Tree => ({
  projects,
  narrowed: false,
  empty: projects.length === 0 ? "Nothing here now." : "",
  you: 0,
  working: 0,
  waiting: [],
  lately: [],
  recent: [],
  serving: null,
  works: 0,
  ...changes,
});

/** Someone on the team. */
export const makeFace = (id: string, name: string, role = ""): Face => ({ id, name, role, face: "fox", hue: 1 });

/** The factory: only what matters in the test is given. */
export const makeFactory = (changes: Partial<Factory> = {}): Factory => ({
  halted: false,
  at_once: [1, 2].map((works) => ({ value: `${works}`, label: `${works} at a time`, on: works === 1, off_limits: false })),
  status: "Team is ready",
  you: 0,
  blank: false,
  agents: [{ face: makeFace("a1", "Sam", "Developer"), tone: "calm", paused: false, label: "At rest" }],
  flows: [{ id: "w1", name: "Feature", tone: "calm", label: "2 steps" }],
  lots: [],
  board: [],
  kanban: null,
  task: null,
  agent: null,
  flow: null,
  give: {
    hint: "Give work",
    closed: "",
    to: [
      { id: "", label: "Nobody yet", about: "", act: "Add task", then: "It stays in the list.", kind: "later", face: null },
      { id: "session", label: "A session with me", about: "", act: "Start a session", then: "A session starts.", kind: "session", face: null },
      { id: "a1", label: "Sam", about: "Developer", act: "Give to Sam", then: "Sam works.", kind: "agent", face: makeFace("a1", "Sam", "Developer") },
      { id: "w1", label: "Feature", about: "2 steps", act: "Give to Feature", then: "The team works.", kind: "flow", face: null },
    ],
    projects: [
      { key: "/home/me/shop", folder: "/home/me/shop", label: "shop", mark: { sign: "cactus", hue: "teal" } },
      { key: "", folder: "", label: "No folder", mark: { sign: "speech-balloon", hue: "violet" } },
    ],
  },
  ...changes,
});

/** An agent as its page shows it. */
export const makeAgent = (changes: Partial<AgentSheet> = {}): AgentSheet => ({
  ...makeFace("a1", "Sam", "Developer"),
  mission: "Write code",
  done: "The tests pass",
  check: "",
  on: true,
  why: "",
  hint: "",
  can_start: false,
  can_pause: true,
  flows: [],
  brain: {
    told: "The one already loaded",
    agents: [],
    models: [
      { value: "", label: "The one already loaded", on: true, off_limits: false },
      { value: "glimmer", label: "Glimmer", on: false, off_limits: false },
    ],
    efforts: [
      { value: "", label: "usual", on: true, off_limits: false },
      { value: "low", label: "low", on: false, off_limits: false },
    ],
    note: "",
  },
  wakes: [
    { value: "work", label: "When you give it work", on: true, off_limits: false },
    { value: "night", label: "Every night at 02:00", on: false, off_limits: false },
  ],
  limits: [{ value: "60", label: "1 h", on: true, off_limits: false }],
  folders: [
    { value: "/home/me/shop", label: "shop", on: true, off_limits: false },
    { value: "/home/me/zoo", label: "zoo", on: false, off_limits: false },
  ],
  rights: [{ value: "write", label: "Write in a private copy", on: true, off_limits: false }],
  alone: [{ value: "commit", label: "Commit without you", on: false, off_limits: false }],
  faces: ["fox", "owl"],
  ...changes,
});

/** A step of a workflow. Without a `face`, one of its two ends. */
export const makeStep = (id: string, changes: Partial<Step> = {}): Step => ({
  id,
  who: "",
  does: "",
  x: 0,
  y: 0,
  wide: 154,
  tall: 94,
  face: null,
  loose: "",
  onward: [],
  back: [],
  mark: null,
  count: "",
  ...changes,
});

/** The request, Sam who writes, Ada who may send it back, the decision. */
export const makeFlow = (changes: Partial<FlowSheet> = {}): FlowSheet => ({
  id: "w1",
  name: "Feature",
  part: "",
  settle: "",
  canvas: {
    part: "part",
    steps: [
      makeStep("start"),
      makeStep("end", { x: 600 }),
      makeStep("s1", { x: 160, who: "a1", does: "Writes it", face: makeFace("a1", "Sam", "Developer"), onward: ["end"] }),
      makeStep("s2", { x: 380, who: "a2", does: "Tests it", face: makeFace("a2", "Ada", "Tests"), back: ["s1"] }),
    ],
    links: [
      { from: "start", to: "s1", back: false, taken: 0 },
      { from: "s1", to: "s2", back: false, taken: 0 },
      { from: "s2", to: "end", back: false, taken: 0 },
      { from: "s2", to: "s1", back: true, taken: 0 },
    ],
  },
  people: [makeFace("a1", "Sam", "Developer"), makeFace("a2", "Ada", "Tests")],
  ...changes,
});

/** A line of the works. */
export const makeRow = (id: string, changes: Partial<Row> = {}): Row => ({
  id,
  opens: true,
  title: `Title of ${id}`,
  project: "shop",
  face: makeFace("a1", "Sam"),
  flow: "",
  chain: [],
  sign: null,
  tone: null,
  label: "",
  since: 0,
  at: 1,
  can: [],
  ...changes,
});

/** A line of the tasks. */
export const makeTaskLine = (id: string, changes: Partial<Line> = {}): Line => ({
  id,
  opens: true,
  title: `Title of ${id}`,
  project: "shop",
  face: makeFace("a1", "Sam"),
  flow: "",
  chain: [],
  sign: null,
  tone: null,
  label: "",
  since: 0,
  at: 1,
  can: [],
  task: id,
  note: "",
  done: false,
  calls: false,
  session: false,
  ...changes,
});

/** A card in a column. */
export const makeCard = (id: string, changes: Partial<Card> = {}): Card => ({
  ...makeTaskLine(id),
  to: [],
  ...changes,
});

/** A column of the board. */
export const makePile = (key: string, changes: Partial<Pile> = {}): Pile => ({
  key,
  name: key,
  takers: [],
  picks: [],
  own: false,
  asks: false,
  calls: false,
  hint: "",
  cards: [],
  ...changes,
});

/** The page of a task. */
export const makeTask = (id: string, changes: Partial<TaskSheet> = {}): TaskSheet => ({
  id,
  title: `Title of ${id}`,
  note: "",
  folder: "/home/me/shop",
  movable: true,
  done: false,
  line: makeTaskLine(id, { task: id }),
  ...changes,
});

import type { Branch, Entry, Item, Page, Standing, Tree } from "./api/types";

const standing: Standing = { bucket: "finished", tone: "calm", sign: "done", label: "Finished", badge: "Finished" };

/** A conversation for a test: only what matters there is given. */
export const makeItem = (changes: Partial<Item> = {}): Item => ({
  id: "c_0a",
  title: "The site",
  project: { key: "/home/me/shop", folder: "/home/me/shop", label: "shop" },
  group: "",
  groups: [],
  phase: "chat",
  updated: 1,
  standing,
  meta: "shop",
  activity: null,
  questions: [],
  sheet: null,
  tabs: [{ part: "log", label: "Log", count: null }],
  front: "log",
  prepared: null,
  beside: null,
  reply: null,
  messages: [],
  approval: null,
  composer: { target: "Say", placeholder: "", next: "", leave: "", can_send: true, can_stop: false, can_hand_over: false },
  usage: null,
  pages: [],
  app: null,
  files_url: "http://0a.localhost/",
  pages_at: 0,
  ...changes,
});

/** Something the agent made. */
export const makePage = (path: string, stays = true): Page => ({
  path,
  kind: "page",
  stays,
  at: 1,
  url: `http://0a.localhost/${path}`,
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
  ...changes,
});

/** What is inside a branch. */
const holds = (all: number): Branch["holds"] => ({ all, you: 0, working: 0 });

/** A project with its sessions, and one group when it is named. */
export const makeBranch = (label: string, sessions: Entry[], group = "", inside: Entry[] = []): Branch => ({
  key: `/home/me/${label}`,
  folder: `/home/me/${label}`,
  label,
  pinned: false,
  holds: holds(sessions.length + inside.length),
  groups: group === "" ? [] : [{ name: group, holds: holds(inside.length), sessions: inside }],
  sessions,
});

/** A tree of these projects. */
export const makeTree = (projects: Branch[], changes: Partial<Tree> = {}): Tree => ({
  projects,
  narrowed: false,
  empty: projects.length === 0 ? "Nothing here now." : "",
  you: 0,
  working: 0,
  next: null,
  serving: null,
  ...changes,
});

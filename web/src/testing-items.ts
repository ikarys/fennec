import type { Entry, Item, Page, Queue, Standing } from "./api/types";

const standing: Standing = { bucket: "finished", tone: "calm", label: "Finished", badge: "Finished" };

/** A conversation for a test: only what matters there is given. */
export const makeItem = (changes: Partial<Item> = {}): Item => ({
  id: "c_0a",
  title: "The site",
  project: { key: "/home/me/shop", folder: "/home/me/shop", label: "shop", needs: 0 },
  phase: "chat",
  updated: 1,
  standing,
  meta: "shop",
  activity: null,
  questions: [],
  sheet: null,
  sheet_at: null,
  log_folded: false,
  messages: [],
  approval: null,
  composer: { target: "Say", placeholder: "", leave: "", can_send: true, can_stop: false, can_hand_over: false },
  usage: null,
  pages: [],
  files_url: "http://0a.localhost/",
  pages_at: 0,
  ...changes,
});

/** Something the agent made. */
export const makePage = (path: string, fresh = false): Page => ({
  path,
  kind: "page",
  fresh,
  url: `http://0a.localhost/${path}`,
});

/** A line of the queue. */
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

/** A queue with one group. */
export const makeQueue = (items: Entry[], bucket: Standing["bucket"] = "finished"): Queue => ({
  projects: [{ key: "/home/me/shop", folder: "/home/me/shop", label: "shop", needs: 0 }],
  groups: items.length === 0 ? [] : [{ bucket, label: "Group", items }],
  summary: "Nothing waits for you",
  running: null,
});

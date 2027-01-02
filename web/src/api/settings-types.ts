import type { Brain, MindChange, Pick } from "./types";

/** The settings of the models. */
export interface ModelSettings {
  /** What new sessions start with. */
  start: Brain;
  /** A model picked in a session leaves what new sessions start with as it is. */
  apart: boolean;
  /** What makes a task ready for an agent. */
  refine: Brain;
  servers: ModelServer[];
  /** The agents that are programs of their own. */
  agents: ModelAgent[];
  /** The address and the name of well-known servers that are not here. */
  public: Pick[];
  /** The one that makes pictures. */
  pictures: Pick[];
  /** How many tokens a model holds, when its server does not say. */
  context: number | null;
  /** What counts when the user does not say, in words. */
  usual_context: string;
}

/** A server that gives models. */
export interface ModelServer {
  /** Its address, which is what it is known by. */
  url: string;
  /** What the user calls it, "" for nothing. */
  name: string;
  /** How it is, in words. */
  standing: string;
  trouble: boolean;
  /** What opens it, which is never said. */
  by: ServerWay["by"];
  /** The names of the headers it is given. */
  kept: string[];
  /** Why it cannot be moved or removed here, "" when it can. */
  fixed: string;
  models: ServedModel[];
}

/** An agent that is a program of its own, with the account of the user. */
export interface ModelAgent {
  id: string;
  name: string;
  /** How it is, in words. */
  standing: string;
  /** What there is to do about its login, "" for nothing. */
  login: "in" | "out" | "";
  models: ServedModel[];
}

/** A model that can be talked to. */
export interface ServedModel {
  id: string;
  label: string;
  standing: string;
  /** It is in the menus. */
  offered: boolean;
  /** By hand: its server does not tell of it. */
  added: boolean;
  /** The name the user gave it, "" for the one of its server. */
  named: string;
  /** How many tokens it holds, as the user says. */
  tokens: number | null;
  /** The same, as far as it is known. */
  holds: number | null;
}

/** One change in the settings of the models. */
export type ModelEdit =
  | { do: "add"; name: string; at: string; way: ServerWay }
  | { do: "change"; url: string; name: string; at: string; way: ServerWay }
  /** `url`: for an agent, its id. The same for `offer`. */
  | { do: "remove" | "look"; url: string }
  | { do: "add_model" | "set_model"; url: string; id: string; label: string; tokens: number | null }
  | { do: "drop_model"; url: string; id: string }
  | { do: "offer"; url: string; id: string; on: boolean }
  | { do: "pictures"; id: string }
  | { do: "context"; tokens: number | null }
  | { do: "apart"; apart: boolean }
  | ({ do: "refine" } & MindChange);

/** A skill. */
export interface SkillLine {
  name: string;
  what: string;
  path: string;
  /** The agent is told of it. */
  on: boolean;
  /** Where it is not so, "" when it is so everywhere. */
  except: string;
}

/** The skills that can be used in one place, and the other places. */
export interface SkillsView {
  places: { project: string; label: string }[];
  group: SkillGroup;
}

/** The skills that can be used in one place. */
export interface SkillGroup {
  /** The folder of the project, "" for what holds in all of them. */
  project: string;
  /** How many are on, and what they cost. */
  note: string;
  skills: SkillLine[];
}

/** An MCP server, and what it can do. */
export interface McpServer {
  name: string;
  /** Where it is, without what opens it. */
  place: string;
  /** Its tools are lent to the agent. */
  on: boolean;
  /** How many are, and what they cost. */
  note: string;
  /** Why it cannot be used, "" when it can. */
  trouble: string;
  /** `acts`: it does not say that it changes nothing. */
  tools: { name: string; about: string; acts: boolean; on: boolean }[];
  /** Where the login of the user is: `none` when there is none to do. */
  login: "none" | "needed" | "done";
  /** How it is set. It names what is kept, and never says its value. */
  form: { at: string; by: ServerWay["by"]; kept: string[]; client: string; has_secret: boolean; scopes: string };
}

/** What opens a server. A value that is kept and left empty stays. */
export type ServerWay =
  | { by: "nothing" }
  | { by: "key"; key: string }
  | { by: "headers"; headers: { name: string; value: string }[] }
  | { by: "login"; client: string; secret: string; scopes: string };

/** The settings of the MCP servers. */
export interface McpSettings {
  servers: McpServer[];
  /** The names of the ones of Claude Code that are not here. */
  found: string[];
}

/** One change about the MCP servers. */
export type McpEdit =
  | { do: "add"; name: string; at: string; way: ServerWay }
  | { do: "change"; name: string; to: string; at: string; way: ServerWay }
  | { do: "import" }
  | { do: "remove" | "look" | "disconnect"; name: string }
  | { do: "turn"; name: string; on: boolean }
  | { do: "tick"; name: string; tool: string; on: boolean };

/** What the sessions take on the disk. */
export interface Storage {
  /** "15 sessions". */
  count: string;
  /** "3 archived". */
  archived: string;
  size: string;
  /** The largest first. */
  rows: StorageRow[];
  /** What else takes room, "" for nothing. */
  foot: string;
  /** What the last change could not do, "" for nothing. */
  said: string;
}

/** One session, with what it takes. */
export interface StorageRow {
  id: string;
  title: string;
  project: string;
  updated: number;
  archived: boolean;
  /** Why it can be neither put away nor deleted now, "" when it can. */
  held: string;
  size: string;
  /** What takes the room, "" when it is small. */
  why: string;
  /** In hundredths of the longest bar. */
  width: number;
}

/** What deleting some sessions does. */
export interface Toll {
  count: string;
  size: string;
  loss: string;
}

/** What is kept from one session to the next. */
export interface MemoryView {
  /** The user, then the folders, then the subjects. */
  sheets: MemorySheet[];
  /** What it costs each session, in words. */
  cost: string;
}

/** What is kept about one thing. */
export interface MemorySheet {
  /** It names the sheet in a change. */
  name: string;
  label: string;
  /** When the agent reads it, and how full it is. */
  note: string;
  /** What the subject covers, `null` for what is not a subject. */
  about: string | null;
  /** The oldest first. */
  facts: MemoryFact[];
}

/** One thing that is kept. */
export interface MemoryFact {
  id: number;
  text: string;
  at: number;
  /** The session it comes from, when it is still there. */
  from: { id: string; title: string } | null;
}

/** A change to the memory. A place is the name of a sheet, or a new subject. */
export type MemoryEdit =
  | { do: "add"; place: string; text: string }
  | { do: "amend"; id: number; text: string }
  | { do: "move"; id: number; place: string }
  | { do: "forget"; id: number }
  | { do: "forget_sheet"; name: string }
  | { do: "describe"; name: string; about: string };

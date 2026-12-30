import type { Brain, Pick } from "./types";

/** The settings of the models. */
export interface ModelSettings {
  /** What new sessions start with. */
  start: Brain;
  /** A model picked in a session leaves what new sessions start with as it is. */
  apart: boolean;
  servers: { url: string; standing: string; up: boolean }[];
  /** The ones that can be talked to. */
  models: { id: string; label: string; standing: string; offered: boolean }[];
  /** The one that makes pictures. */
  pictures: Pick[];
  /** How many tokens a model holds, when its server does not say. */
  context: number | null;
  /** Why each one cannot be changed here, "" when it can. */
  fixed: { servers: string; pictures: string; context: string };
}

/** One change in the settings of the models. */
export type ModelEdit =
  | { do: "add" | "remove"; url: string }
  | { do: "offer"; id: string; on: boolean }
  | { do: "pictures"; id: string }
  | { do: "context"; tokens: number | null }
  | { do: "apart"; apart: boolean };

/** The skills of one place. */
export interface SkillGroup {
  /** The folder of the project, "" for the user's own. */
  project: string;
  label: string;
  /** How many are on, and what they cost. */
  note: string;
  skills: { name: string; what: string; path: string; on: boolean }[];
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
  form: { at: string; by: McpWay["by"]; kept: string[]; client: string; has_secret: boolean; scopes: string };
}

/** What opens an MCP server. A value that is kept and left empty stays. */
export type McpWay =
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
  | { do: "add"; name: string; at: string; way: McpWay }
  | { do: "change"; name: string; to: string; at: string; way: McpWay }
  | { do: "import" }
  | { do: "remove" | "look" | "disconnect"; name: string }
  | { do: "turn"; name: string; on: boolean }
  | { do: "tick"; name: string; tool: string; on: boolean };

import { ask } from "./client";
import type { McpEdit, McpSettings, MemoryEdit, MemoryView, ModelEdit, ModelSettings, SkillsView, Storage, Toll } from "./settings-types";

/** The settings of the models. */
export const getModels = (): Promise<ModelSettings> => ask("settings/models");

/** Changes something about the models. Gives the settings it leaves. */
export const editModels = (edit: ModelEdit): Promise<ModelSettings> => ask("settings/models", edit);

/** The skills that can be used in a project, "" for what holds in all of them. */
export const getSkills = (project: string): Promise<SkillsView> => ask(`settings/skills?${new URLSearchParams({ project })}`);

/** Tells the agent of skills in a project, or no more. "" for all of them. */
export const tellSkills = (project: string, names: string[], on: boolean): Promise<SkillsView> => ask("settings/skills", { project, names, on });

/** What a skill says to the agent. */
export const readSkill = async (project: string, name: string): Promise<string> =>
  (await ask<{ text: string }>(`settings/skill?${new URLSearchParams({ project, name })}`)).text;

/** The MCP servers. */
export const getMcp = (): Promise<McpSettings> => ask("settings/mcp");

/** Changes something about them. Gives the settings it leaves, once the servers it is about have answered. */
export const editMcp = (edit: McpEdit): Promise<McpSettings> => ask("settings/mcp", edit);

/** Starts the login of the user to a server. Gives the page to log in on, which sends the browser back here. */
export const connectMcp = async (name: string): Promise<string> =>
  (await ask<{ page: string }>("settings/mcp/connect", { name, origin: window.location.origin })).page;

/** Ends a login with the address the browser came back to. */
export const finishMcp = (address: string): Promise<McpSettings> => ask("settings/mcp/finish", { address });

/** The sessions, with what each one takes on the disk. */
export const getStorage = (): Promise<Storage> => ask("settings/sessions");

/** Puts sessions away, or deletes them for good. Gives what is left. */
export const cleanSessions = (what: "archive" | "remove", ids: string[]): Promise<Storage> => ask("settings/sessions", { do: what, ids });

/** What deleting these sessions frees and loses. */
export const getToll = (ids: string[]): Promise<Toll> => ask("settings/sessions/toll", { ids });

/** Has a new session look for what to keep in these ones. Gives the new one. */
export const learnFrom = async (ids: string[]): Promise<string> => (await ask<{ id: string }>("settings/memory/learn", { ids })).id;

/** What is kept from one session to the next. */
export const getMemory = (): Promise<MemoryView> => ask("settings/memory");

/** Changes something about it. Gives what it leaves. */
export const editMemory = (edit: MemoryEdit): Promise<MemoryView> => ask("settings/memory", edit);

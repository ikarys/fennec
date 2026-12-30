import { ask } from "./client";
import type { McpEdit, McpSettings, ModelEdit, ModelSettings, SkillGroup } from "./settings-types";

/** The settings of the models. */
export const getModels = (): Promise<ModelSettings> => ask("settings/models");

/** Changes something about the models. Gives the settings it leaves. */
export const editModels = (edit: ModelEdit): Promise<ModelSettings> => ask("settings/models", edit);

/** The skills, by place. */
export const getSkills = (): Promise<SkillGroup[]> => ask("settings/skills");

/** Tells the agent of a skill, or no more. */
export const tellSkill = (name: string, on: boolean): Promise<SkillGroup[]> => ask("settings/skills", { name, on });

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

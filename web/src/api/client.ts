import { HEADER, key, refuse } from "./key";
import type { Factory, Listing, Refined } from "./factory-types";
import type { Detail } from "./step-types";
import type { Accepted, AppView, Brain, CommandMenu, Folders, Handed, Hosts, Insight, Item, Launch, InsightLook, Makeup, MindChange, ModelStatus, NewCommand, OpenedFile, Passage, Pick, Profile, Recipe, Search, Tree } from "./types";

/** Asks the server. A refusal throws its own words, made to be shown, and has for cause what the system said of it. */
export async function ask<T>(path: string, body?: unknown, signal?: AbortSignal): Promise<T> {
  return send(path, body === undefined ? { signal } : { signal, method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
}

/** Sends a request with the key of the page. */
async function send<T>(path: string, options: RequestInit): Promise<T> {
  const answer = await fetch(`/api/${path}`, { ...options, headers: { ...options.headers, [HEADER]: key() } });
  const data = (await answer.json().catch(() => null)) as (T & { error?: string; detail?: string }) | null;
  if (!answer.ok || data === null) {
    const why = data?.error ?? `Request failed (${answer.status})`;
    if (answer.status === 401) refuse(why);
    throw new Error(why, { cause: data?.detail });
  }
  return data;
}

const at = (path: string): string => `?path=${encodeURIComponent(path)}`;

/** Every session under its project, narrowed to what is looked for. */
export const getTree = ({ find, only }: Search): Promise<Tree> =>
  ask(`conversations?${new URLSearchParams({ find, ...(only && { only }) })}`);

/** How the user arranges the tree. */
export type Arrangement = "projects/place" | "projects/pin" | "projects/archive" | "projects/remove" | "groups" | "groups/rename" | "groups/remove";

/** Arranges the tree. */
export const arrange = (what: Arrangement, body: object): Promise<unknown> => ask(what, body);

/** One conversation. */
export const getItem = (id: string): Promise<Item> => ask(`conversations/${id}`);

/** Where a new conversation works. */
export interface Start {
  /** "" for none. */
  folder: string;
  /** A group of its project, "" for none. */
  group: string;
  /** Who puts its files in its folder, as in the others of this folder when absent. */
  filing?: string;
  /** Who answers, the agent of the session when absent. */
  agent?: string;
}

/** Starts a conversation. Refused when `text` cannot be said there. */
export const createItem = ({ folder, group, filing, agent }: Start, text = ""): Promise<Item> =>
  ask("conversations", { source: folder, group, text, ...(filing !== undefined && { filing }), ...(agent !== undefined && { agent }) });

/** Who can put the files of a new conversation in its folder. */
export const getFiling = ({ folder, filing }: Start): Promise<Pick[]> =>
  ask(`filing?${new URLSearchParams({ folder, ...(filing !== undefined && { chosen: filing }) })}`);

/** Who one can talk to, and who is `chosen`, "" for the agent of the session. */
export const getHosts = (chosen: string): Promise<Hosts> => ask(`hosts?${new URLSearchParams({ chosen })}`);

/** What fills the model of a conversation. */
export const getContext = (id: string): Promise<Makeup> => ask(`conversations/${id}/context`);

/** What the user can do in a conversation, beside accepting files. */
export type Action = "messages" | "unsay" | "hurry" | "replay" | "handoff" | "verdict" | "answers" | "start" | "prepared" | "remove" | "cancel" | "stop" | "discard" | "restore" | "undo" | "refresh" | "delete" | "proposal" | "settings" | "app" | "terminal" | "errand" | "servers" | "compact" | "reveal" | "keep" | "remarks" | "seen";

/** Does something in a conversation and returns what it became. */
export const act = (id: string, action: Action, body: object = {}): Promise<Item> =>
  ask(`conversations/${id}/${action}`, body);

/** Where a terminal is. A browser cannot send a header there. */
const terminalAt = (place: string): string => `ws://${window.location.host}/api/${place}/terminal?key=${key()}`;

/** Where the terminal of a conversation is. */
export const terminalAddress = (id: string): string => terminalAt(`conversations/${id}`);

/** Where what a server prints is. */
export const outputAddress = (id: string, server: number): string => terminalAt(`conversations/${id}/servers/${server}`);

/** What the project of a conversation can start, read in its files. */
export const getOffers = async (id: string): Promise<Recipe[]> => (await ask<{ offers: Recipe[] }>(`conversations/${id}/servers`)).offers;

/** Where the user logs in to an agent, or out of it. */
export const doorAddress = (agent: string, way: "in" | "out"): string => terminalAt(`settings/agents/${agent}/${way}`);

/** Hands a file to the agent of a conversation; resolves to what the message that goes with it names. */
export const hand = async (id: string, file: File): Promise<Handed> => {
  const options: RequestInit = { method: "POST", headers: { "Content-Type": "application/octet-stream" }, body: file };
  return send(`conversations/${id}/files?name=${encodeURIComponent(file.name)}`, options);
};

/** Starts a session that holds all up to a message. Gives the new one. */
export const fork = (id: string, at: number): Promise<Item> => ask(`conversations/${id}/fork`, { at });

/** Where the app of a conversation stands, with the end of what it printed. */
export const getApp = (id: string): Promise<AppView> => ask(`conversations/${id}/app`);

/** What the user decided for the files that wait. */
export interface Decision {
  paths: string[];
  commit?: { message: string; branch: string };
}

/** Puts files in the user's folder, and commits them when asked. */
export const accept = (id: string, decision: Decision): Promise<Accepted> =>
  ask(`conversations/${id}/accept`, decision);

/** What a step of the agent showed. */
export const getStep = (id: string, step: number): Promise<Detail> => ask(`conversations/${id}/steps/${step}`);

/** What changed in a file, since the moment that was picked. Without one, the backend picks it. */
export const getDiff = (id: string, path: string, since?: string): Promise<OpenedFile> =>
  ask(`conversations/${id}/diff${at(path)}${since === undefined ? "" : `&since=${since}`}`);

/** What changed in a file when it went in the folder, with these files. */
export const getFiled = async (id: string, path: string, filed: string): Promise<string> =>
  (await ask<OpenedFile>(`conversations/${id}/diff${at(path)}&filed=${encodeURIComponent(filed)}`)).diff;

/** A Markdown file, with what changed in it. */
export const getText = (id: string, path: string): Promise<Passage[]> => ask(`conversations/${id}/text${at(path)}`);

/** What is looked at in the factory: an agent, a workflow, a task, or everything. */
export interface Look {
  agent?: string;
  flow?: string;
  task?: string;
  /** "true" to have the board in columns. */
  columns?: "true" | "false";
  /** The only project the columns show, "" for all. */
  project?: string;
}

/** The screen of the factory. */
export const getFactory = (look: Look): Promise<Factory> => ask(`factory?${new URLSearchParams({ ...look })}`);

/** Does something in the factory. Gives the id of what was added, "" for nothing. */
export const manage = async (what: string, body: object = {}): Promise<string> =>
  (await ask<{ id?: string }>(`factory/${what}`, body)).id ?? "";

/** What a text would add if it was split in tasks. Writes nothing. */
export const splitTasks = (text: string): Promise<Listing> => ask("factory/tasks/split", { text });

/** Makes a task ready for an agent, as the user wishes. Changes nothing, and stops with `signal`. */
export const refineTask = (id: string, wish: string, signal: AbortSignal): Promise<Refined> =>
  ask(`factory/tasks/${id}/refine`, { wish }, signal);

/** Who a session can hand its work to. */
export const getLaunch = (): Promise<Launch> => ask("factory/launch");

/** Where one writes: in a session, else in the folder a new one starts in. "" for none. */
export interface Here {
  id: string;
  folder: string;
}

/** What can be called for what is typed. */
export const getCommands = (typed: string, here: Here): Promise<CommandMenu> =>
  ask(`commands?${new URLSearchParams({ typed, ...here })}`);

/** Keeps a command. Gives how to call it. */
export const keepCommand = async (here: Here, command: NewCommand): Promise<string> =>
  (await ask<{ call: string }>("commands", { ...here, ...command })).call;

/** Folders to pick from. */
export const listFolders = (path: string): Promise<Folders> => ask(`folders${at(path)}`);

/** Makes a folder in another one, and gives what it holds. */
export const makeFolder = (inside: string, name: string): Promise<Folders> => ask("folders", { inside, name });

/** The model that answers in a session, "" for a new one. */
export const getStatus = (session: string): Promise<ModelStatus> => ask(`status?${new URLSearchParams({ session })}`);

/** What a new session thinks with. */
export const getBrain = (): Promise<Brain> => ask("mind");

/** Chooses what new sessions think with. */
export const think = (change: MindChange): Promise<Brain> => ask("mind", change);

/** What the projects took over a period. */
export const getInsight = (look: InsightLook): Promise<Insight> => ask(`insight?${new URLSearchParams({ ...look })}`);

/** What Fennec costs, and where the time goes. */
export const getProfile = (): Promise<Profile> => ask("profile");

/** Tells the model that the user is there: it wakes up meanwhile. */
export const wake = (): Promise<unknown> => ask("wake", {}).catch(() => undefined);

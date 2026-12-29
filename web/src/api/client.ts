import type { Accepted, Folders, Item, ModelStatus, Passage, Profile, Queue } from "./types";

/** Asks the server. A refusal throws its own words, made to be shown. */
async function ask<T>(path: string, body?: unknown): Promise<T> {
  const options: RequestInit =
    body === undefined
      ? {}
      : { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) };
  const answer = await fetch(`/api/${path}`, options);
  const data = (await answer.json().catch(() => null)) as (T & { error?: string }) | null;
  if (!answer.ok || data === null) {
    throw new Error(data?.error ?? `Request failed (${answer.status})`);
  }
  return data;
}

const at = (path: string): string => `?path=${encodeURIComponent(path)}`;

/** The queue, of one project when given. */
export const getQueue = (project: string | null): Promise<Queue> =>
  ask(`conversations${project === null ? "" : `?project=${encodeURIComponent(project)}`}`);

/** One conversation. */
export const getItem = (id: string): Promise<Item> => ask(`conversations/${id}`);

/** Starts a conversation in a folder, "" for none. */
export const createItem = (source: string): Promise<Item> => ask("conversations", { source });

/** What the user can do in a conversation, beside accepting files. */
export type Action = "messages" | "handoff" | "answers" | "start" | "cancel" | "stop" | "discard" | "proposal" | "settings";

/** Does something in a conversation and returns what it became. */
export const act = (id: string, action: Action, body: object = {}): Promise<Item> =>
  ask(`conversations/${id}/${action}`, body);

/** What the user decided for the files that wait. */
export interface Decision {
  paths: string[];
  commit?: { message: string; branch: string };
}

/** Puts files in the user's folder, and commits them when asked. */
export const accept = (id: string, decision: Decision): Promise<Accepted> =>
  ask(`conversations/${id}/accept`, decision);

/** What changed in a file. */
export const getDiff = async (id: string, path: string): Promise<string> =>
  (await ask<{ diff: string }>(`conversations/${id}/diff${at(path)}`)).diff;

/** A Markdown file, with what changed in it. */
export const getText = (id: string, path: string): Promise<Passage[]> => ask(`conversations/${id}/text${at(path)}`);

/** Folders to pick from. */
export const listFolders = (path: string): Promise<Folders> => ask(`folders${at(path)}`);

/** The model that answers. */
export const getStatus = (): Promise<ModelStatus> => ask("status");

/** What Fennec costs, and where the time goes. */
export const getProfile = (): Promise<Profile> => ask("profile");

/** Tells the model that the user is there: it wakes up meanwhile. */
export const wake = (): Promise<unknown> => ask("wake", {}).catch(() => undefined);

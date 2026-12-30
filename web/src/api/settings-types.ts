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

/** A few words, with what they mean. */
export interface Bit {
  text: string;
  /** How many steps, how many files, lines written, lines taken away, what went wrong. */
  tone: "plain" | "steps" | "files" | "new" | "gone" | "bad";
}

/** What a step is for. */
export type StepKind = "think" | "compact" | "read" | "search" | "write" | "test" | "run" | "look" | "draw" | "ask";

/** Something the agent does or did. */
export interface Line {
  /** Its number, to ask for its detail. `null` when there is none. */
  id: number | null;
  kind: StepKind;
  state: "now" | "done" | "bad";
  /** What it does, in words. */
  what: string;
  /** What it is used on, as it was written. "" when the words say it all. */
  on: string;
  /** What it came to. */
  gives: Bit[];
  /** How long it took, "" while it runs. */
  time: string;
  /** Since when it runs, 0 once over. */
  since: number;
  /** It is worth being open without being asked. */
  open: boolean;
  /** What it shows so far, while it runs. */
  printed: string;
}

/** One line of what was done: words of the agent, or a step. */
export type WorkRow = { row: "words"; text: string } | ({ row: "step" } & Line);

/** What was done for one answer. */
export interface Work {
  /** All of it, in a few words. */
  summary: Bit[];
  /** Oldest first. */
  rows: WorkRow[];
}

/** A command the agent asks to run on the machine of the user. */
export interface Errand {
  /** Names it. */
  number: number;
  /** Exactly as it will run. */
  command: string;
  /** Why the agent wants it, "" when it does not say. */
  why: string;
  /** It asks for a password: only the terminal can run it. */
  by_hand: boolean;
  /** It can be allowed for the whole session. */
  repeats: boolean;
  /** The same programs can be allowed, whatever their arguments, for the whole session. */
  programs: boolean;
  /** Every command can be allowed for the whole session. */
  all: boolean;
  /** All that is without risk can be allowed with it. */
  fences: boolean;
  /** The name of the server it starts, "" for a command that ends by itself. */
  server: string;
}

/** What the user says of it. */
export type Word = "run" | "session" | "programs" | "all" | "fence" | "terminal" | "refuse";

/** What is being done now. */
export interface Doings {
  /** Oldest first. The last one is what happens now. */
  rows: WorkRow[];
  /** What happens now, for a line that stands alone. */
  line: string;
  /** The command that waits for the word of the user. */
  asks: Errand | null;
}

/** What a step shows once it is opened. */
export interface Detail {
  /** What it was used on, whole. */
  title: string;
  form: "plain" | "diff" | "output" | "thought";
  text: string;
  /** What was seen or made, in base64. */
  picture?: { mime: string; data: string };
}

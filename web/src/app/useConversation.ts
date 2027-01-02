import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "../api/client";
import type { Doings } from "../api/step-types";
import type { Accepted, Brain, Handed, Item, MindChange } from "../api/types";
import { replace, stay } from "./useAddress";
import { useAttempt } from "./useAttempt";
import type { Attempts } from "./useAttempt";

/** One side of the page: a conversation or a new request, all of it from the server, and what can be asked there. */
export interface Conversation extends Pick<Attempts, "error" | "detail" | "attempt"> {
  /** From the address, `null` for a new request. */
  id: string | null;
  /** The same, once read; the one before stays until then. */
  item: Item | null;
  /** Chooses who answers: here, else in a new request. */
  think: (change: MindChange) => Promise<unknown>;
  /** Does something here. Resolves to whether it went. */
  act: (action: api.Action, body?: object) => Promise<boolean>;
  accept: (decision: api.Decision) => Promise<Accepted | undefined>;
  /**
   * Says something, in a new conversation when none is open. With a `flow`, hands the work over: "" for its agent alone.
   * `typed`: the user wrote it in the line, where `!` runs a command. Resolves to the conversation, `null` when it did not go.
   */
  say: (words: { text: string; files: string[]; flow?: string; typed?: boolean }, start: api.Start) => Promise<Item | null>;
  /**
   * Hands a file to the agent, in a new conversation when none is open, or `into` the one an earlier file made. Resolves to
   * where it went, `null` when it did not.
   */
  give: (file: File, start: api.Start, into?: string) => Promise<Given | null>;
  /** Goes on another way from a message, in a new conversation. */
  fork: (at: number) => Promise<unknown>;
  /** Reads it again. */
  read: () => Promise<void>;
  /** What an agent does now, as it comes: for this one, or not. */
  hear: (of: string | undefined, live: Doings) => void;
}

/** A file the agent was handed. */
export interface Given {
  /** The conversation it is in: what is typed about it is for that one. */
  place: string;
  file: Handed;
  /** The user went elsewhere meanwhile: what they type is no longer for it. */
  left: boolean;
}

/** What a conversation tells the rest of the page. */
interface Around {
  /** One was made: nothing else tells it. */
  onMade: () => Promise<unknown>;
  /** Who will answer a new request was chosen. */
  onBrain: (brain: Brain) => void;
}

/** Keeps one side of the page in step with the server. */
export function useConversation(id: string | null, { onMade, onBrain }: Around): Conversation {
  const [last, setItem] = useState<Item | null>(null);
  // A new request shows nothing of the one before, not even for a moment: its line must be there to be written in.
  const item = id === null ? null : last;
  const { error, detail, attempt, forget } = useAttempt();
  // What is wanted now: an answer that comes too late is for something else.
  const wanted = useRef(id);
  wanted.current = id;

  const keep = useCallback((next: Item): void => {
    if (next.id !== wanted.current) return;
    // Two answers can cross: the older one says nothing new.
    setItem((now) => (now?.id === next.id && now.updated > next.updated ? now : next));
  }, []);
  const read = useCallback(async (): Promise<void> => {
    if (wanted.current !== null) keep(await api.getItem(wanted.current));
  }, [keep]);
  const hear = useCallback((of: string | undefined, live: Doings): void => {
    setItem((now) => (now !== null && now.id === of ? { ...now, live } : now));
  }, []);

  useEffect(() => {
    if (id === null) {
      setItem(null);
      forget();
      return;
    }
    void attempt(read);
  }, [id, attempt, forget, read]);

  /** Shows a conversation that was just made, unless the user is no longer where they asked for it: making it takes time. */
  const show = (made: Item, still: () => boolean): void => {
    if (!still()) return;
    wanted.current = made.id;
    keep(made);
    replace(id ?? "", made.id);
  };

  /** Goes to a conversation that is being made. Resolves to which one it is. */
  const enter = async (making: Promise<Item>): Promise<string> => {
    const still = stay(id ?? "");
    const made = await making;
    show(made, still);
    await onMade();
    return made.id;
  };

  const ask = async (action: api.Action, body?: object): Promise<Item | null> => {
    if (item === null) return null;
    const still = stay(id ?? "");
    const next = await attempt(() => api.act(item.id, action, body));
    if (next === undefined) return null;
    // What was said can start another session: that one answers.
    if (next.id === item.id) keep(next);
    else show(next, still);
    return next;
  };
  const act = async (action: api.Action, body?: object): Promise<boolean> => (await ask(action, body)) !== null;

  return {
    id,
    item,
    error,
    detail,
    attempt,
    read,
    hear,
    act,
    think: (change) => (item === null ? attempt(() => api.think(change).then(onBrain)) : act("settings", change)),
    fork: (at) =>
      attempt(async () => {
        if (item !== null) await enter(api.fork(item.id, at));
      }),
    accept: (decision) =>
      attempt(async () => {
        if (item === null) throw new Error("Open a conversation first");
        const done = await api.accept(item.id, decision);
        keep(await api.getItem(item.id));
        return done;
      }),
    give: async (file, start, into) => {
      const given = await attempt(async () => {
        // The one that is open, read or not.
        const place = into ?? item?.id ?? id ?? (await enter(api.createItem(start)));
        const handed = await api.hand(place, file);
        return { place, file: handed, left: wanted.current !== place };
      });
      return given ?? null;
    },
    say: async (words, start) => {
      const action = words.flow === undefined ? "messages" : "handoff";
      if (item !== null) return ask(action, words);
      const sent = await attempt(async () => {
        // Open, but not read yet: the words are for it, not for a new one.
        if (id !== null) {
          const said = await api.act(id, action, words);
          keep(said);
          return said;
        }
        const still = stay("");
        const made = await api.createItem(start, words.text);
        const said = await api.act(made.id, action, words);
        show(said, still);
        return said;
      });
      return sent ?? null;
    },
  };
}

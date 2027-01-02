import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "../api/client";
import { listen } from "../api/events";
import type { Accepted, Brain, Change, Handed, Item, MindChange, ModelStatus, Search, Tree } from "../api/types";
import { call } from "./call";
import { isBlank, open, stay, useAddress } from "./useAddress";
import { useAttempt } from "./useAttempt";

/** The model server can swap models at any time. */
const LOOK_AT_MODEL = 60_000;

/** What the page knows, all of it from the server, and what it can ask. */
export interface Fennec {
  /** The sessions, narrowed to what is looked for. */
  tree: Tree | null;
  search: Search;
  setSearch: (search: Search) => void;
  /** Runs something the user asked. A refusal is said, and gives `undefined`. */
  attempt: <T>(action: () => Promise<T>) => Promise<T | undefined>;
  /** The open conversation, from its address. */
  id: string | null;
  /** The same, once read; the one before stays until then. */
  item: Item | null;
  model: ModelStatus | null;
  /** Who will answer in a new request. */
  brain: Brain | null;
  /** Chooses who answers: in the open conversation, else in a new request. */
  think: (change: MindChange) => Promise<unknown>;
  /** Reads again who can answer, after it was set. */
  look: () => void;
  online: boolean;
  /** What went wrong last. */
  error: string;
  /** What the system said of it, "" when the words hold it all. */
  detail: string;
  /** Does something in the open conversation. Resolves to whether it went. */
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
  /** Goes on another way from a message of the open conversation, in a new one. */
  fork: (at: number) => Promise<unknown>;
}

/** A file the agent was handed. */
export interface Given {
  /** The conversation it is in: what is typed about it is for that one. */
  place: string;
  file: Handed;
  /** The user went elsewhere meanwhile: what they type is no longer for it. */
  left: boolean;
}

/** Keeps the page in step with the server. */
export function useFennec(): Fennec {
  const id = useAddress();
  const [search, setSearch] = useState<Search>({ find: "", only: null });
  const [tree, setTree] = useState<Tree | null>(null);
  const [item, setItem] = useState<Item | null>(null);
  const [model, setModel] = useState<ModelStatus | null>(null);
  const [next, setNext] = useState<Brain | null>(null);
  const [online, setOnline] = useState(true);
  const { error, detail, attempt, forget } = useAttempt();
  // What is wanted now: an answer that comes too late is for something else.
  const wanted = useRef({ id, search });
  wanted.current = { id, search };

  const keep = useCallback((next: Item): void => {
    if (next.id !== wanted.current.id) return;
    // Two answers can cross: the older one says nothing new.
    setItem((now) => (now?.id === next.id && now.updated > next.updated ? now : next));
  }, []);

  const readTree = useCallback(async (): Promise<Tree> => {
    const asked = wanted.current.search;
    const next = await api.getTree(asked);
    if (asked === wanted.current.search) setTree(next);
    return next;
  }, []);

  // Changes come in bursts while an agent works: one reading at a time, and one more when something came meanwhile.
  const reading = useRef({ now: false, again: false });
  const refresh = useCallback(async (): Promise<void> => {
    const state = reading.current;
    if (state.now) {
      state.again = true;
      return;
    }
    state.now = true;
    do {
      state.again = false;
      const open = wanted.current.id;
      // A failure needs no word: the lost link is already said, and the next change reads again.
      await Promise.allSettled([readTree(), open === null ? undefined : api.getItem(open).then(keep)]);
    } while (state.again);
    state.now = false;
  }, [keep, readTree]);

  useEffect(() => {
    if (id === null) {
      setItem(null);
      forget();
      return;
    }
    void attempt(() => api.getItem(id).then(keep));
  }, [id, attempt, forget, keep]);

  useEffect(() => {
    void readTree().catch(() => undefined);
  }, [search, readTree]);

  // Opens on what waits for the user; with nothing waiting, on a new request.
  useEffect(() => {
    void api.wake();
    if (!isBlank()) return;
    const still = stay();
    readTree().then(
      ({ next }) => {
        if (next !== null && still()) open(next);
      },
      () => undefined,
    );
  }, [readTree]);

  const look = useCallback((): void => {
    void api.getStatus(wanted.current.id ?? "").then(setModel, () => setModel(null));
    void api.getBrain().then(setNext, () => undefined);
  }, []);

  // Each session has its own model, and that one its own memory.
  const thinker = item?.brain?.models.find((pick) => pick.on)?.value;
  useEffect(look, [look, id, thinker]);

  useEffect(() => {
    const back = (): void => {
      look();
      void api.wake();
      // Models can be loaded and stopped from elsewhere: the menus of the open session change with them.
      void refresh();
    };
    const timer = setInterval(look, LOOK_AT_MODEL);
    window.addEventListener("focus", back);
    const stop = listen({
      onOpen: () => {
        setOnline(true);
        look();
        void refresh();
      },
      onLost: () => setOnline(false),
      onChange: (change: Change) => {
        const { id: of, live } = change;
        if (live !== undefined) {
          // It comes many times a second, and nothing else changed: there is nothing to read.
          setItem((now) => (now !== null && now.id === of ? { ...now, live } : now));
          return;
        }
        if (of !== undefined && change.call !== undefined) call(of, change.call);
        void refresh();
      },
    });
    return () => {
      clearInterval(timer);
      window.removeEventListener("focus", back);
      stop();
    };
  }, [look, refresh]);

  const ask = async (action: api.Action, body?: object): Promise<Item | null> => {
    if (item === null) return null;
    const still = stay();
    const next = await attempt(() => api.act(item.id, action, body));
    if (next === undefined) return null;
    // What was said can start another session: that one answers.
    if (next.id === item.id) keep(next);
    else show(next, still);
    return next;
  };
  const act = async (action: api.Action, body?: object): Promise<boolean> => (await ask(action, body)) !== null;

  /** Shows a conversation that was just made, unless the user is no longer where they asked for it: making it takes time. */
  const show = (made: Item, still: () => boolean): void => {
    if (!still()) return;
    wanted.current.id = made.id;
    keep(made);
    open(made.id);
  };

  /** Goes to a conversation that is being made. Resolves to which one it is. */
  const enter = async (making: Promise<Item>): Promise<string> => {
    const still = stay();
    const made = await making;
    show(made, still);
    // Nothing tells that a conversation was made: the tree is read again.
    await refresh();
    return made.id;
  };

  return {
    tree,
    search,
    setSearch,
    attempt,
    id,
    item,
    model,
    brain: next,
    think: (change) => (item === null ? attempt(() => api.think(change).then(setNext)) : act("settings", change)),
    look: () => {
      look();
      void refresh();
    },
    online,
    error,
    detail,
    act,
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
        return { place, file: handed, left: wanted.current.id !== place };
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
        const still = stay();
        const made = await api.createItem(start, words.text);
        const said = await api.act(made.id, action, words);
        show(said, still);
        return said;
      });
      return sent ?? null;
    },
  };
}

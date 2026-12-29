import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "../api/client";
import { listen } from "../api/events";
import type { Accepted, Change, Item, ModelStatus, Queue } from "../api/types";
import { reason } from "../ui/text";
import { call } from "./call";
import { open, useAddress } from "./useAddress";

/** The model server can swap models at any time. */
const LOOK_AT_MODEL = 60_000;

/** What the page knows, all of it from the server, and what it can ask. */
export interface Fennec {
  queue: Queue | null;
  /** Key of the shown project, `null` for all. */
  project: string | null;
  pickProject: (key: string | null) => void;
  /** The open conversation, from its address. */
  id: string | null;
  /** The same, once read; the one before stays until then. */
  item: Item | null;
  model: ModelStatus | null;
  online: boolean;
  /** What went wrong last. */
  error: string;
  /** Does something in the open conversation. Resolves to whether it went. */
  act: (action: api.Action, body?: object) => Promise<boolean>;
  accept: (decision: api.Decision) => Promise<Accepted | undefined>;
  /** Says something, in a new conversation when none is open. */
  say: (text: string, folder: string) => Promise<boolean>;
  /** Starts a conversation in a folder. A refusal is thrown: the dialog shows it. */
  create: (folder: string) => Promise<void>;
}

/** Keeps the page in step with the server. */
export function useFennec(): Fennec {
  const id = useAddress();
  const [project, setProject] = useState<string | null>(null);
  const [queue, setQueue] = useState<Queue | null>(null);
  const [item, setItem] = useState<Item | null>(null);
  const [model, setModel] = useState<ModelStatus | null>(null);
  const [online, setOnline] = useState(true);
  const [error, setError] = useState("");
  // What is wanted now: an answer that comes too late is for something else.
  const wanted = useRef({ id, project });
  wanted.current = { id, project };

  const keep = useCallback((next: Item): void => {
    if (next.id !== wanted.current.id) return;
    // Two answers can cross: the older one says nothing new.
    setItem((now) => (now?.id === next.id && now.updated > next.updated ? now : next));
  }, []);

  const readQueue = useCallback(async (): Promise<Queue> => {
    const asked = wanted.current.project;
    const next = await api.getQueue(asked);
    if (asked === wanted.current.project) setQueue(next);
    return next;
  }, []);

  /** Runs something the user asked, and says what went wrong. */
  const attempt = useCallback(async <T>(action: () => Promise<T>): Promise<T | undefined> => {
    setError("");
    try {
      return await action();
    } catch (problem) {
      setError(reason(problem));
      return undefined;
    }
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
      await Promise.allSettled([readQueue(), open === null ? undefined : api.getItem(open).then(keep)]);
    } while (state.again);
    state.now = false;
  }, [keep, readQueue]);

  useEffect(() => {
    if (id === null) {
      setItem(null);
      setError("");
      return;
    }
    void attempt(() => api.getItem(id).then(keep));
  }, [id, attempt, keep]);

  useEffect(() => {
    void readQueue().catch(() => undefined);
  }, [project, readQueue]);

  // Opens on what waits for the user; with nothing waiting, on a new request.
  useEffect(() => {
    void api.wake();
    if (wanted.current.id !== null) return;
    readQueue().then(
      ({ groups }) => {
        const first = groups.find((group) => group.bucket === "needs")?.items[0];
        if (first !== undefined && wanted.current.id === null) open(first.id);
      },
      () => undefined,
    );
  }, [readQueue]);

  // A conversation opened from elsewhere brings its project: a filter would hide it from the queue.
  const own = item?.project.key;
  useEffect(() => {
    if (own !== undefined) setProject((now) => (now === null ? null : own));
  }, [own, item?.id]);

  useEffect(() => {
    const look = (): void => void api.getStatus().then(setModel, () => setModel(null));
    const back = (): void => {
      look();
      void api.wake();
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
        if (change.id !== undefined && change.call !== undefined) call(change.id, change.call);
        void refresh();
      },
    });
    return () => {
      clearInterval(timer);
      window.removeEventListener("focus", back);
      stop();
    };
  }, [refresh]);

  const pickProject = (key: string | null): void => {
    setProject(key);
    wanted.current.project = key;
    // "All" only lifts the filter. A project moves away from the conversation of another one.
    if (key === null || own === undefined || own === key) return;
    readQueue().then(
      ({ groups }) => open(groups[0]?.items[0]?.id ?? null),
      () => undefined,
    );
  };

  const act = async (action: api.Action, body?: object): Promise<boolean> => {
    if (item === null) return false;
    const next = await attempt(() => api.act(item.id, action, body));
    if (next !== undefined) keep(next);
    return next !== undefined;
  };

  const create = async (folder: string): Promise<void> => {
    const made = await api.createItem(folder);
    wanted.current.id = made.id;
    keep(made);
    open(made.id);
    // Nothing tells that a conversation was made: the queue is read again.
    await refresh();
  };

  return {
    queue,
    project,
    pickProject,
    id,
    item,
    model,
    online,
    error,
    act,
    create,
    accept: (decision) =>
      attempt(async () => {
        if (item === null) throw new Error("Open a conversation first");
        const done = await api.accept(item.id, decision);
        keep(await api.getItem(item.id));
        return done;
      }),
    say: async (text, folder) => {
      if (item !== null) return act("messages", { text });
      const sent = await attempt(async () => {
        const made = await api.createItem(folder);
        wanted.current.id = made.id;
        keep(await api.act(made.id, "messages", { text }));
        open(made.id);
      });
      return sent !== undefined || wanted.current.id !== null;
    },
  };
}

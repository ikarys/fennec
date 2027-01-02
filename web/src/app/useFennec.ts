import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "../api/client";
import { listen } from "../api/events";
import type { Brain, Change, ModelStatus, Search, Tree } from "../api/types";
import { call } from "./call";
import { EMPTY, seat } from "./sides";
import { useAddress } from "./useAddress";
import { useConversation } from "./useConversation";
import type { Conversation } from "./useConversation";

/** The model server can swap models at any time. */
const LOOK_AT_MODEL = 60_000;

/** One side of the page. */
export interface SideOf {
  /** The place that holds it: it stays the same when the other side comes or goes. */
  place: number;
  talk: Conversation;
  /** The keys and the tree act on it. */
  on: boolean;
}

/** What the page knows, all of it from the server, and what it can ask. */
export interface Fennec {
  /** The sessions, narrowed to what is looked for. */
  tree: Tree | null;
  search: Search;
  setSearch: (search: Search) => void;
  /** What is on the screen, left then right: one conversation, or two. */
  sides: SideOf[];
  /** The one the user is in. */
  front: Conversation;
  model: ModelStatus | null;
  /** Who will answer in a new request. */
  brain: Brain | null;
  /** Reads again who can answer, after it was set. */
  look: () => void;
  online: boolean;
}

/** Keeps the page in step with the server. */
export function useFennec(): Fennec {
  const shown = useAddress();
  const seats = useRef(EMPTY);
  seats.current = seat(seats.current, shown);
  const { held, order } = seats.current;
  const [search, setSearch] = useState<Search>({ find: "", only: null });
  const [tree, setTree] = useState<Tree | null>(null);
  const [model, setModel] = useState<ModelStatus | null>(null);
  const [next, setNext] = useState<Brain | null>(null);
  const [online, setOnline] = useState(true);
  const asked = useRef(search);
  asked.current = search;

  const readTree = useCallback(async (): Promise<void> => {
    const now = asked.current;
    const next = await api.getTree(now);
    // An answer that comes too late is for something else.
    if (now === asked.current) setTree(next);
  }, []);
  const around = { onMade: () => readTree().catch(() => undefined), onBrain: setNext };
  const one = useConversation(held[0] || null, around);
  const other = useConversation(held[1] || null, around);
  const front = order[shown.on] === 1 ? other : one;
  const open = useRef(front.id);
  open.current = front.id;
  const [{ read: readOne, hear: hearOne }, { read: readOther, hear: hearOther }] = [one, other];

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
      // A failure needs no word: the lost link is already said, and the next change reads again.
      await Promise.allSettled([readTree(), readOne(), readOther()]);
    } while (state.again);
    state.now = false;
  }, [readTree, readOne, readOther]);

  useEffect(() => {
    void readTree().catch(() => undefined);
  }, [search, readTree]);

  useEffect(() => void api.wake(), []);

  const look = useCallback((): void => {
    void api.getStatus(open.current ?? "").then(setModel, () => setModel(null));
    void api.getBrain().then(setNext, () => undefined);
  }, []);

  // Each session has its own model, and that one its own memory.
  const thinker = front.item?.brain?.models.find((pick) => pick.on)?.value;
  useEffect(look, [look, front.id, thinker]);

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
          hearOne(of, live);
          hearOther(of, live);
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
  }, [look, refresh, hearOne, hearOther]);

  return {
    tree,
    search,
    setSearch,
    sides: order.map((place, side) => ({ place, talk: place === 1 ? other : one, on: side === shown.on })),
    front,
    model,
    brain: next,
    look: () => {
      look();
      void refresh();
    },
    online,
  };
}

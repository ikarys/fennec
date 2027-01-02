import { Suspense, lazy, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import * as api from "../api/client";
import type { ComposerState, Item } from "../api/types";
import type { Keep } from "../care/SessionActs";
import { Composer } from "../composer/Composer";
import { FactoryScreen } from "../factory/FactoryScreen";
import { QuickNote } from "../factory/QuickNote";
import { InsightScreen } from "../insight/InsightScreen";
import { ItemPage } from "../item/ItemPage";
import type { ItemPageProps } from "../item/ItemPage";
import { Hint } from "../keys/Hint";
import { KeysDialog } from "../keys/KeysDialog";
import { ModelLine } from "../keys/ModelLine";
import { Palette } from "../keys/Palette";
import type { Deed } from "../keys/Palette";
import { useKeys, write } from "../keys/useKeys";
import { UsageScreen } from "../profile/UsageScreen";
import { Home } from "../request/Home";
import { NewProjectDialog } from "../request/NewProjectDialog";
import { NewRequestDialog } from "../request/NewRequestDialog";
import { SettingsScreen } from "../settings/SettingsScreen";
import { SessionTree } from "../tree/SessionTree";
import type { Place } from "../tree/SessionTree";
import { Side } from "../tree/Side";
import { useFolds } from "../tree/useFolds";
import { RunContext } from "../ui/CodeBlock";
import { useFlag } from "../ui/useFlag";
import { Icon } from "../ui/Icon";
import { Dock } from "./Dock";
import type { Screen } from "./Dock";
import { open, openFactory, openScreen, useFactoryAddress, useScreenAddress } from "./useAddress";
import { useFennec } from "./useFennec";
import { useFiling } from "./useFiling";
import { useHost } from "./useHost";
import { useSeen } from "./useSeen";
import "./App.css";

/** Read once it is wanted: it weighs as much as the rest of the page. */
const TerminalPane = lazy(() => import("../terminal/TerminalPane").then((all) => ({ default: all.TerminalPane })));
const ServerPane = lazy(() => import("../servers/ServerPane").then((all) => ({ default: all.ServerPane })));

/** What is shown beside a session. */
interface Shell {
  /** Which session, `null` for nothing. */
  of: string | null;
  /** The server whose output it is, `null` for anything else. */
  server: number | null;
  /** The file that is looked at, "" for none yet. `null` when it is not the preview. */
  path: string | null;
  /** It is the files of the session. */
  files?: boolean;
  /** How many times it was asked for. */
  asked: number;
}

const HIDDEN: Shell = { of: null, server: null, path: null, asked: 0 };

/** Name under which the last picked folder is remembered. */
const LAST_FOLDER = "lastFolder";

/** A new request that works on no file. */
const NOWHERE: Place = { folder: "", label: "", group: "" };

/** The line for a new request: nothing runs. */
const FRESH: ComposerState = {
  placeholder: "Say what you want",
  next: "",
  next_files: [],
  leave: "",
  can_hurry: false,
  waiting: [],
  can_stop: false,
  can_hand_over: true,
  wants_words: true,
  unfinished: "",
};

/** The whole page. */
export function App() {
  const fennec = useFennec();
  const { tree, id, item, act, attempt } = fennec;
  const factoryAt = useFactoryAddress();
  /** A screen over the others. */
  const over = useScreenAddress()?.screen;
  // A work can be opened by its own address too, from a notification: it still belongs to the factory.
  const work = item !== null && item.id === id && item.factory ? item : null;
  const session = work === null && factoryAt === null ? id : null;
  const screen: Screen = over ?? (work !== null || factoryAt !== null ? "factory" : "sessions");
  /** The session to go back to. */
  const left = useRef<string | null>(null);
  if (screen === "sessions" && (id === null || item?.id === id)) left.current = id;
  useSeen(item, screen === "sessions" && item?.id === session);
  const [folded, fold] = useFlag("sideFolded");
  const folds = useFolds();
  const [linked, link] = useFlag("linkedPictures");
  const [picking, setPicking] = useState(false);
  const [making, setMaking] = useState(false);
  const [noting, setNoting] = useState(false);
  const [helping, setHelping] = useState(false);
  const [finding, setFinding] = useState(false);
  const [place, setPlace] = useState(NOWHERE);
  /** Who will put the files of a new request in its folder. */
  const filing = useFiling(place.folder, id === null);
  /** Who will answer it. */
  const next = useHost(id === null);
  const fresh = { folder: place.folder, group: place.group, filing: filing.chosen, agent: next.chosen };
  /** The message to open a session at: where the words looked for were found. */
  const [aim, setAim] = useState<{ id: string; at: number } | null>(null);
  const [shell, setShell] = useState<Shell>(HIDDEN);
  /** Where the page of the session draws its preview, beside it. */
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  const openAt = (id: string, at?: number): void => {
    setAim(at === undefined ? null : { id, at });
    open(id);
  };

  const start = (where: Place): void => {
    // The line must be there to be written in.
    flushSync(() => {
      setPlace(where);
      open(null);
    });
    write();
  };
  /** A new request beside the open session, in the same folder. */
  const startHere = (): void => start(item === null ? place : { ...item.project, group: "" });
  const move = (step: 1 | -1): void => {
    if (screen !== "sessions") return;
    // Only what is shown: folded branches are skipped. The address is ahead of the page: two quick presses move twice.
    const lines = [...document.querySelectorAll<HTMLElement>(".leaf")].map((line) => line.dataset);
    const now = lines.findIndex(({ id }) => id === window.location.hash.slice(1));
    const next = lines[now < 0 ? (step > 0 ? 0 : lines.length - 1) : Math.max(0, Math.min(lines.length - 1, now + step))];
    if (next?.id !== undefined) openAt(next.id, next.at === undefined ? undefined : Number(next.at));
  };
  useKeys({ move, start: startHere, keys: () => setHelping(true), find: () => setFinding(true) });

  useEffect(() => {
    document.title = item?.title || "Fennec";
  }, [item?.title]);
  const untouched = tree !== null && !tree.narrowed && tree.projects.length === 0;
  useEffect(() => {
    if (id === null && untouched) write();
  }, [id, untouched]);

  const show = (to: Screen): void => {
    // From one of its pages too: the button leads to all the work.
    if (to === "factory") openFactory();
    else if (to !== "sessions") to !== screen && openScreen(to);
    else if (screen === "sessions") fold();
    else open(left.current);
  };

  const deeds: Deed[] = [
    { name: "New request", icon: "plus", hot: "n", run: startHere },
    { name: "Quick note", icon: "note", hot: "q", run: () => setNoting(true) },
    { name: "Factory", icon: "factory", run: () => openFactory() },
    { name: "Insight", icon: "insight", run: () => openScreen("insight") },
    { name: "Machine", icon: "usage", run: () => openScreen("usage") },
    { name: "Settings", icon: "settings", run: () => openScreen("settings") },
    { name: "All the keys", icon: "command", hot: "?", run: () => setHelping(true) },
  ];

  const keep: Keep = {
    archive: (one, archived) => attempt(() => api.act(one, "settings", { archived })),
    rename: (one, title) => api.act(one, "settings", { title }),
    remove: (one) =>
      attempt(async () => {
        await api.act(one, "remove");
        if (one === id) open(null);
      }),
  };
  const showTerminal = (of: string): void => setShell(({ asked }) => ({ of, server: null, path: null, asked: asked + 1 }));
  const page = (of: Item) => {
    const terminal: ItemPageProps["terminal"] = {
      open: shell.of === of.id && shell.server === null && shell.path === null && !shell.files,
      show: () => showTerminal(of.id),
      hide: () => setShell(HIDDEN),
      watch: (server) => setShell(({ asked }) => ({ of: of.id, server, path: null, asked: asked + 1 })),
    };
    const side: ItemPageProps["side"] = {
      open: shell.of !== of.id ? null : shell.files ? "files" : shell.path !== null ? "preview" : null,
      slot,
      path: shell.path ?? "",
      show: (path) => setShell(({ asked }) => ({ of: of.id, server: null, path, asked })),
      review: () => setShell(({ asked }) => ({ of: of.id, server: null, path: null, files: true, asked })),
      hide: () => setShell(HIDDEN),
    };
    // Shown first: it says by itself why a command cannot run there now.
    const run = (text: string): Promise<boolean> => {
      terminal.show();
      return act("terminal", { text });
    };
    // Nobody types in a work of the factory.
    const mine = !of.factory;
    return (
      <main className="app__main">
        <RunContext value={mine ? run : null}>
          <ItemPage
            key={of.id}
            item={of}
            aim={aim?.id === of.id ? aim : null}
            pictures={!linked}
            act={act}
            fork={fennec.fork}
            accept={fennec.accept}
            begin={(other) => attempt(() => api.act(other, "start"))}
            keep={keep}
            terminal={mine ? terminal : null}
            side={mine ? side : null}
          />
        </RunContext>
      </main>
    );
  };
  const line = (of: Item | null) => (
    <footer className="app__foot">
      <Composer
        place={of?.id ?? "new"}
        here={{ id: of?.id ?? "", folder: of === null ? place.folder : "" }}
        state={of?.composer ?? FRESH}
        // One that brings its model starts with it: the menu would show another.
        brain={of !== null ? of.brain : next.host?.model ? null : fennec.brain}
        host={of === null ? next.host : of.host}
        onHost={(host) => (of === null ? next.choose(host) : act("settings", { agent: host.id }))}
        closed={of?.prepared != null}
        filing={of === null ? filing.picks : of.filing}
        onFiling={async (to) => (of === null ? filing.choose(to) : act("settings", { filing: to }))}
        leave={of?.leave ?? []}
        onLeave={(leave) => act("settings", { leave })}
        filesUrl={of?.files_url ?? ""}
        error={fennec.error}
        detail={fennec.detail}
        onMind={fennec.think}
        onSend={async (text, files) => {
          const now = await fennec.say({ text, files, typed: true }, fresh);
          // A command that asks for a password is waited for there.
          if (now?.messages.at(-1)?.ran?.terminal === true) showTerminal(now.id);
          return now !== null;
        }}
        onStop={() => act("stop")}
        onUnsay={(at) => act("unsay", { at })}
        onHurry={(at) => act("hurry", at === undefined ? {} : { at })}
        onHandOver={async (text, files, flow) => (await fennec.say({ text, files, flow }, fresh)) !== null}
        onGoOn={() => act("start")}
        onGive={(file, into) => fennec.give(file, fresh, into)}
        onNew={startHere}
        context={of?.context ?? null}
        onCompact={() => act("compact")}
        onMove={move}
      />
      <Hint session={of !== null} onKeys={() => setHelping(true)} />
    </footer>
  );
  /** Checks a folder, remembers it, and starts a request in it. The caller closes its window after. */
  const useFolder = async (folder: string): Promise<void> => {
    // It says what is wrong with this folder, if something is.
    if (folder !== "") await api.getFiling({ folder, group: "" });
    if (folder !== "") localStorage.setItem(LAST_FOLDER, folder);
    // The closing window gives the focus back to its button: the line takes it after.
    start({ folder, label: folder.split("/").findLast((part) => part !== "") ?? "", group: "" });
  };
  const model = <ModelLine model={fennec.model} online={fennec.online} onUsage={() => openScreen("usage")} />;

  const hide = (): void => setShell(HIDDEN);
  /** The server whose output is shown. Once it is removed, nothing is. */
  const watched = item?.id === session ? item?.servers?.list.find((server) => server.id === shell.server) : undefined;
  const beside = session !== null && shell.of === session && (shell.server === null || watched !== undefined);

  /** The page of the session draws it: its preview or its files. */
  const drawn = shell.path !== null || shell.files === true;

  const sessions = (
    <>
      <Side
        tree={tree}
        search={fennec.search}
        onSearch={fennec.setSearch}
        onNew={startHere}
        folds={folds}
        onFold={fold}
        foot={model}
      >
        {tree !== null && (
          <SessionTree
            tree={tree}
            folds={folds}
            current={session}
            onOpen={openAt}
            onNew={start}
            onArrange={(what, body) => attempt(() => api.arrange(what, body))}
            onName={api.arrange}
            onRemove={(key) =>
              attempt(async () => {
                await api.arrange("projects/remove", { key });
                if (session !== null && item?.project.key === key) open(null);
              })
            }
            onFile={(session, group) => attempt(() => api.act(session, "settings", { group }))}
            onUnder={(session, under) => attempt(() => api.act(session, "settings", { under }))}
            keep={keep}
          />
        )}
      </Side>
      <section className="app__work">
        {session !== null && (
          <button type="button" className="app__back" onClick={() => open(null)}>
            <Icon name="chevron" />
            Sessions{" "}
            {tree !== null && tree.you > 0 && <em>{tree.you}</em>}
          </button>
        )}
        {session !== null && item !== null && !item.factory ? (
          page(item)
        ) : (
          <main className="app__main">
            {session === null && (
              <Home
                place={place}
                recent={tree?.recent ?? []}
                waiting={tree?.waiting ?? []}
                lately={tree?.lately ?? []}
                onPlace={start}
                onPick={() => setPicking(true)}
                onNewProject={() => setMaking(true)}
                onOpen={openAt}
              />
            )}
          </main>
        )}
        {line(session === null ? null : item)}
      </section>
      {beside && drawn && <div ref={setSlot} className="app__aside" />}
      {beside && !drawn && (
        <Suspense>
          {watched === undefined ? (
            <TerminalPane address={api.terminalAddress(session)} asked={shell.asked} onEnd={hide} onClose={hide} />
          ) : (
            <ServerPane key={watched.round} session={session} server={watched} asked={shell.asked} onOrder={(order) => act("servers", order)} onClose={hide} />
          )}
        </Suspense>
      )}
    </>
  );
  return (
    <>
      <div className="app">
        <Dock screen={screen} waiting={{ sessions: tree?.you, factory: tree?.works }} folded={folded} onPick={show} onNote={() => setNoting(true)} />
        {screen === "insight" && <InsightScreen />}
        {screen === "usage" && <UsageScreen />}
        {screen === "settings" && (
          <SettingsScreen
            pictures={!linked}
            onPictures={link}
            onChange={fennec.look}
            onOpen={openAt}
            onRemoved={(gone) => {
              // There is nothing to go back to.
              if (left.current !== null && gone.includes(left.current)) left.current = null;
            }}
          />
        )}
        {/* Hidden, not removed: what is being typed stays. */}
        <div className={["app__sessions", session !== null && "app__sessions--open", folded && "app__sessions--folded", beside && "app__sessions--beside"].filter(Boolean).join(" ")} hidden={screen !== "sessions"}>
          {sessions}
        </div>
        <FactoryScreen
          shown={screen === "factory"}
          at={work === null ? (factoryAt ?? "") : `work/${work.id}`}
          tree={tree}
          work={
            work && (
              <>
                {page(work)}
                {line(work)}
              </>
            )
          }
          foot={model}
        />
      </div>
      {/* Always there: what was typed is found again. */}
      <QuickNote shown={noting} here={item === null ? place : item.project} onClose={() => setNoting(false)} />
      {finding && <Palette deeds={deeds} onOpen={openAt} onClose={() => setFinding(false)} />}
      {helping && <KeysDialog onClose={() => setHelping(false)} />}
      {picking && (
        <NewRequestDialog
          initial={localStorage.getItem(LAST_FOLDER) ?? ""}
          onClose={() => setPicking(false)}
          onUse={async (folder) => {
            await useFolder(folder);
            flushSync(() => setPicking(false));
          }}
        />
      )}
      {making && (
        <NewProjectDialog
          initial={localStorage.getItem(LAST_FOLDER) ?? ""}
          onClose={() => setMaking(false)}
          onUse={async (folder) => {
            await useFolder(folder);
            flushSync(() => setMaking(false));
          }}
        />
      )}
    </>
  );
}

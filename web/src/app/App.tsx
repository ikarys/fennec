import { useEffect, useState } from "react";
import { flushSync } from "react-dom";
import * as api from "../api/client";
import type { Keep } from "../care/SessionActs";
import { FactoryScreen } from "../factory/FactoryScreen";
import { QuickNote } from "../factory/QuickNote";
import { InsightScreen } from "../insight/InsightScreen";
import { KeysDialog } from "../keys/KeysDialog";
import { ModelLine } from "../keys/ModelLine";
import { Palette } from "../keys/Palette";
import type { Deed } from "../keys/Palette";
import { useKeys, write } from "../keys/useKeys";
import { UsageScreen } from "../profile/UsageScreen";
import { Home } from "../request/Home";
import { NewProjectDialog } from "../request/NewProjectDialog";
import { NewRequestDialog } from "../request/NewRequestDialog";
import { SessionLine } from "../session/SessionLine";
import { SessionPage } from "../session/SessionPage";
import { useShell } from "../session/useShell";
import { SettingsScreen } from "../settings/SettingsScreen";
import { Panes } from "../split/Panes";
import { SessionTree } from "../tree/SessionTree";
import type { Place } from "../tree/SessionTree";
import { Side } from "../tree/Side";
import { useFolds } from "../tree/useFolds";
import { useFlag } from "../ui/useFlag";
import { Icon } from "../ui/Icon";
import { Dock } from "./Dock";
import type { Screen } from "./Dock";
import { close, here, open, openBeside, openFactory, openScreen, openSessions, turnTo, useDesk, useFactoryAddress, useScreenAddress } from "./useAddress";
import type { Conversation } from "./useConversation";
import { useFennec } from "./useFennec";
import { useFiling } from "./useFiling";
import { useHost } from "./useHost";
import { useSeen } from "./useSeen";
import "./App.css";

/** Name under which the last picked folder is remembered. */
const LAST_FOLDER = "lastFolder";

/** Width from which two sides are shown together, as in `Panes.css`. */
const ROOM_FOR_TWO = "(min-width: 1001px)";

/** A new request that works on no file. */
const NOWHERE: Place = { folder: "", label: "", group: "" };

/** The whole page. */
export function App() {
  const fennec = useFennec();
  const { tree, sides, front } = fennec;
  const { id, item, attempt } = front;
  const factoryAt = useFactoryAddress();
  /** A screen over the others. */
  const over = useScreenAddress()?.screen;
  // A work can be opened by its own address too, from a notification: it still belongs to the factory.
  const work = item !== null && item.id === id && item.factory ? item : null;
  const session = work === null && factoryAt === null ? id : null;
  const screen: Screen = over ?? (work !== null || factoryAt !== null ? "factory" : "sessions");
  useDesk(screen === "sessions" && (id === null || item?.id === id));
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
  const asking = sides.some(({ talk }) => talk.id === null);
  const filing = useFiling(place.folder, asking);
  /** Who will answer it. */
  const next = useHost(asking);
  const fresh = {
    start: { folder: place.folder, group: place.group, filing: filing.chosen, agent: next.chosen },
    filing,
    host: next,
    brain: fennec.brain,
  };
  /** The message to open a session at: where the words looked for were found. */
  const [aim, setAim] = useState<{ id: string; at: number } | null>(null);
  const shell = useShell();
  const other = sides.find(({ on }) => !on)?.talk ?? null;
  const reads = screen === "sessions";
  useSeen(item, reads && item?.id === session);
  // Out of sight on a narrow page, or under what stands beside the one in front.
  useSeen(other?.item ?? null, reads && other?.item?.id === other?.id && !shell.isFor(id, item) && window.matchMedia(ROOM_FOR_TWO).matches);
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
    // Only what is shown: folded branches are skipped, and the other side is stepped over. The address is ahead of the page:
    // two quick presses move twice.
    const lines = [...document.querySelectorAll<HTMLElement>(".leaf:not([data-beside])")].map((line) => line.dataset);
    const open = here();
    const now = lines.findIndex(({ id }) => id === open);
    const next = lines[now < 0 ? (step > 0 ? 0 : lines.length - 1) : Math.max(0, Math.min(lines.length - 1, now + step))];
    if (next?.id !== undefined) openAt(next.id, next.at === undefined ? undefined : Number(next.at));
  };
  const turn = (): boolean => {
    if (!reads || other === null) return false;
    // Enter would press what is left there.
    if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
    turnTo(other.id ?? "");
    return true;
  };
  useKeys({ move, turn, start: startHere, keys: () => setHelping(true), find: () => setFinding(true) });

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
    else openSessions();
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
        close(one);
      }),
  };
  const pageOf = (talk: Conversation, onClose?: () => void) =>
    talk.item && <SessionPage talk={talk} item={talk.item} aim={aim} pictures={!linked} keep={keep} shell={shell} onClose={onClose} />;
  const lineOf = (talk: Conversation) => (
    <SessionLine talk={talk} fresh={fresh} two={sides.length === 2} onNew={startHere} onMove={move} onKeys={() => setHelping(true)} onTerminal={shell.openTerminal} />
  );
  /** One side: a session or a new request, and the line under it. */
  const draw = (talk: Conversation, onClose?: () => void) => (
    <>
      {talk.id !== null && (
        <button type="button" className="app__back" onClick={() => open(null)}>
          <Icon name="chevron" />
          Sessions{" "}
          {tree !== null && tree.you > 0 && <em>{tree.you}</em>}
        </button>
      )}
      {talk.id !== null && talk.item !== null && !talk.item.factory ? (
        pageOf(talk, onClose)
      ) : (
        <main className="app__main">
          {talk.id === null && (
            <Home
              place={place}
              recent={tree?.recent ?? []}
              waiting={tree?.waiting ?? []}
              lately={tree?.lately ?? []}
              onPlace={start}
              onPick={() => setPicking(true)}
              onNewProject={() => setMaking(true)}
              onOpen={openAt}
              onClose={onClose}
            />
          )}
        </main>
      )}
      {lineOf(talk)}
    </>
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
            other={other?.id ? { id: other.id, at: sides[0]?.on ? "right" : "left" } : null}
            onOpen={openAt}
            onBeside={openBeside}
            onNew={start}
            onArrange={(what, body) => attempt(() => api.arrange(what, body))}
            onName={api.arrange}
            onRemove={(key) =>
              attempt(async () => {
                await api.arrange("projects/remove", { key });
                close(...sides.flatMap(({ talk }) => (talk.item?.project.key === key ? [talk.item.id] : [])));
              })
            }
            onFile={(session, group) => attempt(() => api.act(session, "settings", { group }))}
            onUnder={(session, under) => attempt(() => api.act(session, "settings", { under }))}
            keep={keep}
          />
        )}
      </Side>
      <Panes sides={sides} shell={shell} draw={draw} />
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
            onRemoved={(gone) => close(...gone)}
          />
        )}
        {/* Hidden, not removed: what is being typed stays. */}
        <div className={["app__sessions", session !== null && "app__sessions--open", folded && "app__sessions--folded"].filter(Boolean).join(" ")} hidden={screen !== "sessions"}>
          {sessions}
        </div>
        <FactoryScreen
          shown={screen === "factory"}
          at={work === null ? (factoryAt ?? "") : `work/${work.id}`}
          tree={tree}
          work={
            work && (
              <>
                {pageOf(front)}
                {lineOf(front)}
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

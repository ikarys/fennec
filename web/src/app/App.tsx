import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import * as api from "../api/client";
import type { ComposerState } from "../api/types";
import { Composer } from "../composer/Composer";
import { ItemPage } from "../item/ItemPage";
import { Hint } from "../keys/Hint";
import { ModelLine } from "../keys/ModelLine";
import { useKeys, write } from "../keys/useKeys";
import { UsageScreen } from "../profile/UsageScreen";
import { Home } from "../request/Home";
import { NewRequestDialog } from "../request/NewRequestDialog";
import { SessionTree } from "../tree/SessionTree";
import type { Place } from "../tree/SessionTree";
import { Side } from "../tree/Side";
import { FilesContext } from "../ui/Markdown";
import { useViewer } from "../viewer/useViewer";
import { Viewer } from "../viewer/Viewer";
import { Dock } from "./Dock";
import type { Screen } from "./Dock";
import { open } from "./useAddress";
import { useFennec } from "./useFennec";
import "./App.css";

/** Name under which the last picked folder is remembered. */
const LAST_FOLDER = "lastFolder";

/** A new request that works on no file. */
const NOWHERE: Place = { folder: "", label: "", group: "" };

/** The line for a new request: nothing runs, nothing to hand over. */
const fresh = ({ label, group }: Place): ComposerState => ({
  target: ["New", ...(label === "" ? [] : ["in", label]), ...(group === "" ? [] : ["/", group])].join(" "),
  placeholder: "Say what you want",
  leave: "",
  can_send: true,
  can_stop: false,
  can_hand_over: false,
});

/** The whole page. */
export function App() {
  const fennec = useFennec();
  const { tree, id, item, act, attempt } = fennec;
  const viewer = useViewer(item);
  const [screen, setScreen] = useState<Screen>("sessions");
  const [picking, setPicking] = useState(false);
  const [place, setPlace] = useState(NOWHERE);
  const [sent, setSent] = useState(0);
  const main = useRef<HTMLElement>(null);

  const start = (where: Place): void => {
    // The line must be there to be written in.
    flushSync(() => {
      setScreen("sessions");
      setPlace(where);
    });
    open(null);
    write();
  };
  /** A new request beside the open session, in the same folder. */
  const startHere = (): void => start(item === null ? place : { ...item.project, group: "" });
  const move = (step: 1 | -1): void => {
    // Only what is shown: folded branches are skipped. The address is ahead of the page: two quick presses move twice.
    const ids = [...document.querySelectorAll<HTMLElement>(".leaf")].map((line) => line.dataset.id ?? "");
    const at = ids.indexOf(window.location.hash.slice(1));
    const next = ids[at < 0 ? (step > 0 ? 0 : ids.length - 1) : Math.max(0, Math.min(ids.length - 1, at + step))];
    if (next !== undefined) open(next);
  };
  useKeys({ move, start: startHere, closeViewer: viewer.view === null ? null : viewer.close });

  // A new conversation, a new state or a message just sent is read from the top; a refresh keeps the place.
  useLayoutEffect(() => {
    main.current?.scrollTo(0, 0);
  }, [item?.id, item?.phase, sent]);
  useEffect(() => {
    document.title = item?.title || "Fennec";
  }, [item?.title]);
  const untouched = tree !== null && !tree.narrowed && tree.projects.length === 0;
  useEffect(() => {
    if (id === null && untouched) write();
  }, [id, untouched]);

  const say = async (text: string): Promise<boolean> => {
    const went = await fennec.say(text, place.folder, place.group);
    setSent((count) => count + 1);
    return went;
  };
  const hidden = item !== null && viewer.view === null ? item.pages[0] : undefined;
  const files = item && { url: item.files_url, show: viewer.show };

  const sessions = (
    <>
      <Side
        tree={tree}
        search={fennec.search}
        onSearch={fennec.setSearch}
        onNew={startHere}
        foot={
          <ModelLine model={fennec.model} usage={item?.usage ?? null} online={fennec.online} onUsage={() => setScreen("usage")} />
        }
      >
        {tree !== null && (
          <SessionTree
            tree={tree}
            current={id}
            onOpen={open}
            onNew={start}
            onArrange={(what, body) => attempt(() => api.arrange(what, body))}
            onName={api.arrange}
            onFile={(session, group) => attempt(() => api.act(session, "settings", { group }))}
          />
        )}
      </Side>
      <section className="app__work">
        <main ref={main} className="app__main">
          {id === null && <Home place={place} onPick={() => setPicking(true)} onNowhere={() => start(NOWHERE)} />}
          {id !== null && item !== null && <ItemPage key={item.id} item={item} act={act} accept={fennec.accept} />}
        </main>
        <footer className="app__foot">
          <Composer
            state={item?.composer ?? fresh(place)}
            error={fennec.error}
            onSend={say}
            onStop={() => act("stop")}
            onHandOver={() => act("handoff")}
            onMove={move}
            onPage={hidden && (() => viewer.show(hidden.path))}
          />
          <Hint />
        </footer>
      </section>
      {item !== null && viewer.view !== null && (
        <Viewer
          id={item.id}
          view={viewer.view}
          pages={item.pages}
          onPick={viewer.show}
          onReload={viewer.reload}
          onClose={viewer.close}
        />
      )}
    </>
  );
  return (
    <FilesContext value={files}>
      <div className={viewer.view === null || screen !== "sessions" ? "app" : "app app--viewing"}>
        <Dock screen={screen} waiting={tree?.you ?? 0} onPick={setScreen} />
        {screen === "usage" ? <UsageScreen /> : <div className="app__sessions">{sessions}</div>}
      </div>
      {picking && (
        <NewRequestDialog
          initial={localStorage.getItem(LAST_FOLDER) ?? ""}
          onClose={() => setPicking(false)}
          onStart={async (source) => {
            await fennec.create(source);
            if (source !== "") localStorage.setItem(LAST_FOLDER, source);
            // The closing window gives the focus back to its button: the line takes it after.
            flushSync(() => setPicking(false));
            write();
          }}
        />
      )}
    </FilesContext>
  );
}

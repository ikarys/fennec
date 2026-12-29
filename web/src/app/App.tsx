import { useEffect, useState } from "react";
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
import { Icon } from "../ui/Icon";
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
  next: "",
  leave: "",
  can_send: true,
  can_stop: false,
  can_hand_over: false,
});

/** The whole page. */
export function App() {
  const fennec = useFennec();
  const { tree, id, item, act, attempt } = fennec;
  const [screen, setScreen] = useState<Screen>("sessions");
  const [picking, setPicking] = useState(false);
  const [place, setPlace] = useState(NOWHERE);

  const start = (where: Place): void => {
    // The line must be there to be written in.
    flushSync(() => {
      setScreen("sessions");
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
    const ids = [...document.querySelectorAll<HTMLElement>(".leaf")].map((line) => line.dataset.id ?? "");
    const at = ids.indexOf(window.location.hash.slice(1));
    const next = ids[at < 0 ? (step > 0 ? 0 : ids.length - 1) : Math.max(0, Math.min(ids.length - 1, at + step))];
    if (next !== undefined) open(next);
  };
  useKeys({ move, start: startHere });

  useEffect(() => {
    document.title = item?.title || "Fennec";
  }, [item?.title]);
  const untouched = tree !== null && !tree.narrowed && tree.projects.length === 0;
  useEffect(() => {
    if (id === null && untouched) write();
  }, [id, untouched]);

  const sessions = (
    <>
      <Side
        tree={tree}
        search={fennec.search}
        onSearch={fennec.setSearch}
        onNew={startHere}
        foot={
          <ModelLine model={fennec.model} online={fennec.online} onUsage={() => setScreen("usage")} />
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
        {id !== null && (
          <button type="button" className="app__back" onClick={() => open(null)}>
            <Icon name="chevron" />
            Sessions{" "}
            {tree !== null && tree.you > 0 && <em>{tree.you}</em>}
          </button>
        )}
        <main className="app__main">
          {id === null && <Home place={place} onPick={() => setPicking(true)} onNowhere={() => start(NOWHERE)} />}
          {id !== null && item !== null && <ItemPage key={item.id} item={item} model={fennec.model} act={act} accept={fennec.accept} begin={(other) => attempt(() => api.act(other, "start"))} />}
        </main>
        <footer className="app__foot">
          <Composer
            state={item?.composer ?? fresh(place)}
            closed={id !== null && item?.prepared != null}
            error={fennec.error}
            onSend={(text) => fennec.say(text, place.folder, place.group)}
            onStop={() => act("stop")}
            onHandOver={(text) => act("handoff", { text })}
            onMove={move}
          />
          <Hint />
        </footer>
      </section>
    </>
  );
  return (
    <>
      <div className="app">
        <Dock screen={screen} waiting={tree?.you ?? 0} onPick={setScreen} />
        {screen === "usage" && <UsageScreen />}
        {/* Hidden, not removed: what is being typed stays. */}
        <div className={id === null ? "app__sessions" : "app__sessions app__sessions--open"} hidden={screen !== "sessions"}>
          {sessions}
        </div>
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
    </>
  );
}

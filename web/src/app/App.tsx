import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import type { ComposerState, Queue } from "../api/types";
import { Composer } from "../composer/Composer";
import { ItemPage } from "../item/ItemPage";
import { KeysBar } from "../keys/KeysBar";
import { useKeys, write } from "../keys/useKeys";
import { ProfileDialog } from "../profile/ProfileDialog";
import { ProjectTabs } from "../queue/ProjectTabs";
import { QueueList } from "../queue/QueueList";
import { Home } from "../request/Home";
import { NewRequestDialog } from "../request/NewRequestDialog";
import { Button } from "../ui/Button";
import { FilesContext } from "../ui/Markdown";
import { useViewer } from "../viewer/useViewer";
import { Viewer } from "../viewer/Viewer";
import { open } from "./useAddress";
import { useFennec } from "./useFennec";
import "./App.css";

/** Name under which the last picked folder is remembered. */
const LAST_FOLDER = "lastFolder";

/** The line for a new request: nothing runs, nothing to hand over. */
const FRESH: ComposerState = {
  target: "New",
  placeholder: "Say what you want",
  leave: "",
  can_send: true,
  can_stop: false,
  can_hand_over: false,
};

/** Why the queue shows nothing. */
function emptiness(queue: Queue | null): string {
  if (queue === null) return "";
  return queue.projects.length === 0 ? "Nothing yet. Say what you want in the line above." : "Nothing in this project yet.";
}

/** The whole page. */
export function App() {
  const fennec = useFennec();
  const { queue, project, id, item, act } = fennec;
  const viewer = useViewer(item);
  const [dialog, setDialog] = useState<"new" | "profile" | null>(null);
  const [sent, setSent] = useState(0);
  const main = useRef<HTMLElement>(null);

  const picked = queue?.projects.find((one) => one.key === project);
  const folder = picked?.folder ?? "";

  const start = (): void => {
    open(null);
    write();
  };
  const move = (step: 1 | -1): void => {
    // Only what is shown: folded groups are skipped. The address is ahead of the page: two quick presses move twice.
    const ids = [...document.querySelectorAll<HTMLElement>(".entry")].map((line) => line.dataset.id ?? "");
    const at = ids.indexOf(window.location.hash.slice(1));
    const next = at < 0 ? (step > 0 ? 0 : ids.length - 1) : Math.max(0, Math.min(ids.length - 1, at + step));
    open(ids[next] ?? null);
  };
  useKeys({ move, start, closeViewer: viewer.view === null ? null : viewer.close });

  // A new conversation, a new state or a message just sent is read from the top; a refresh keeps the place.
  useLayoutEffect(() => {
    main.current?.scrollTo(0, 0);
  }, [item?.id, item?.phase, sent]);
  useEffect(() => {
    document.title = item?.title || "Fennec";
  }, [item?.title]);
  useEffect(() => {
    if (id === null && queue?.summary === "") write();
  }, [id, queue?.summary]);

  const say = async (text: string): Promise<boolean> => {
    const went = await fennec.say(text, folder);
    setSent((count) => count + 1);
    return went;
  };
  const hidden = item !== null && viewer.view === null ? item.pages[0] : undefined;
  const files = item && { url: item.files_url, show: viewer.show };

  return (
    <FilesContext value={files}>
      <div className={viewer.view === null ? "app" : "app app--viewing"}>
        <header className="app__top">
          <button type="button" className="app__brand" title="New request" onClick={start}>
            <span className="app__logo" aria-hidden="true" />
            Fennec
          </button>
          <ProjectTabs projects={queue?.projects ?? []} current={project} onPick={fennec.pickProject} />
          <div className="app__new">
            <Button kind="plain" title="New request in a folder you pick" onPress={() => setDialog("new")}>
              New
            </Button>
          </div>
        </header>
        <div className="app__shell">
          <aside className="app__queue" aria-label="Queue">
            <QueueList groups={queue?.groups ?? []} current={id} mixed={project === null} empty={emptiness(queue)} onOpen={open} />
          </aside>
          <section className="app__detail">
            <Composer
              state={item?.composer ?? (folder === "" ? FRESH : { ...FRESH, target: `New in ${picked?.label}` })}
              error={fennec.error}
              onSend={say}
              onStop={() => act("stop")}
              onHandOver={() => act("handoff")}
              onMove={move}
              onPage={hidden && (() => viewer.show(hidden.path))}
              onPickFolder={id === null ? () => setDialog("new") : undefined}
            />
            <main ref={main} className="app__main">
              {id === null && <Home folder={folder} />}
              {id !== null && item !== null && <ItemPage key={item.id} item={item} act={act} accept={fennec.accept} />}
            </main>
          </section>
        </div>
        <KeysBar
          queue={queue}
          model={fennec.model}
          usage={item?.usage ?? null}
          online={fennec.online}
          onOpen={open}
          onProfile={() => setDialog("profile")}
        />
      </div>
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
      {dialog === "profile" && <ProfileDialog onClose={() => setDialog(null)} />}
      {dialog === "new" && (
        <NewRequestDialog
          initial={localStorage.getItem(LAST_FOLDER) ?? ""}
          onClose={() => setDialog(null)}
          onStart={async (source) => {
            await fennec.create(source);
            if (source !== "") localStorage.setItem(LAST_FOLDER, source);
            // The closing window gives the focus back to its button: the line takes it after.
            flushSync(() => setDialog(null));
            write();
          }}
        />
      )}
    </FilesContext>
  );
}

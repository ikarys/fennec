import { useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { flushSync } from "react-dom";
import type { AppView, Page } from "../api/types";
import { Acts } from "../ui/Acts";
import { Button } from "../ui/Button";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { Icon } from "../ui/Icon";
import { ago } from "../ui/text";
import { useFlag } from "../ui/useFlag";
import { AppOutput } from "./AppOutput";
import { KINDS, nameOf } from "./kinds";
import { LayoutPicker } from "./LayoutPicker";
import { useLayout } from "./layouts";
import { Shelf } from "./Shelf";
import { TextPage } from "./TextPage";
import type { View } from "./usePreview";
import "./Preview.css";

/** Name under which it is remembered that the list only shows its drawings. */
const SLIM = "slimShelf";

/** Props for {@link Preview}. */
export interface PreviewProps {
  /** The conversation it belongs to. */
  id: string;
  /** What is looked at, `null` until something is picked. */
  view: View | null;
  pages: Page[];
  app: AppView | null;
  onPick: (path: string) => void;
  onReload: () => void;
  /** Why no file can be deleted now, "" when it can. */
  held: string;
  /** Deletes a file. Says whether it is gone. */
  onDelete: (path: string) => Promise<boolean>;
  /** Nothing is looked at any more. */
  onClose: () => void;
  /** Shows a file in the file explorer of the machine. */
  onReveal: (path: string) => Promise<unknown>;
  /** Stops the app, or starts it again. */
  onRun: (order: "stop" | "restart") => Promise<unknown>;
}

/** The file before or after the one that is looked at, as the list shows them. The server is passed over. */
function neighbour(preview: HTMLElement | null, down: boolean): HTMLElement | undefined {
  const items = [...(preview?.querySelectorAll<HTMLElement>(".shelf__item") ?? [])];
  const at = items.findIndex((item) => item.ariaPressed === "true");
  const isFile = (item: HTMLElement): boolean => item.dataset["kind"] !== "app";
  return down ? items.slice(at + 1).find(isFile) : items.slice(0, Math.max(at, 0)).findLast(isFile);
}

/**
 * The arrows go through the files as the list shows them. The server is passed over: opening it starts it. Elsewhere on the
 * page they go through the sessions.
 */
function browse(event: KeyboardEvent<HTMLElement>): void {
  const down = event.key === "ArrowDown";
  if (!down && event.key !== "ArrowUp") return;
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || (event.target as Element).matches("select")) return;
  event.preventDefault();
  event.stopPropagation();
  const next = neighbour(event.currentTarget, down);
  next?.focus();
  next?.click();
}

/** What the agent made, one thing at a time, and beside it the list of all there is. */
export function Preview({ id, view, pages, app, held, onPick, onReload, onDelete, onClose, onReveal, onRun }: PreviewProps) {
  const [slim, thin] = useFlag(SLIM);
  const [layout, lay] = useLayout();
  const [output, setOutput] = useState(false);
  /** Path of the file to delete, once the user confirms. */
  const [deleting, setDeleting] = useState<string | null>(null);
  const whole = useRef<HTMLElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const known = pages.find((page) => page.path === view?.path);
  const doomed = pages.find((page) => page.path === deleting);
  const server = known?.kind === "app" ? app : null;
  const stopped = server?.state === "stopped";
  const restart = (): Promise<unknown> => onRun("restart").then(onReload);
  /** The next file takes the place of the one that is looked at: several go one after the other. */
  const drop = async (path: string): Promise<void> => {
    const next = neighbour(whole.current, true) ?? neighbour(whole.current, false);
    if (!(await onDelete(path))) return;
    // Nothing takes the focus under a dialog.
    flushSync(() => setDeleting(null));
    if (path !== view?.path) return;
    if (next === undefined) return onClose();
    next.click();
    next.focus();
  };
  /** Delete asks to delete what is looked at. The arrows go through the files. */
  const press = (event: KeyboardEvent<HTMLElement>): void => {
    if (event.key !== "Delete") return browse(event);
    if (deleting !== null || held !== "" || known === undefined || known.loss === "" || (event.target as Element).matches("select")) return;
    event.preventDefault();
    event.stopPropagation();
    setDeleting(known.path);
  };
  return (
    <section ref={whole} className={`preview preview--${slim ? "slim" : layout}`} aria-label="Preview" onKeyDown={press}>
      <header className="preview__bar">
        {view !== null && (
          <>
            <Icon name={known === undefined ? "file" : KINDS[known.kind].icon} />
            <b title={view.path}>{known === undefined ? view.path : nameOf(known)}</b>
            <Said server={server} at={known?.at ?? 0} />
          </>
        )}
        <div className="preview__tools">
          {server !== null && (
            <Button kind="icon" title="Output of the server" onPress={() => setOutput(!output)}>
              <Icon name="log" />
            </Button>
          )}
          {view !== null && !stopped && (
            <Button kind="icon" title={server === null ? "Reload" : "Restart the server"} onPress={server === null ? onReload : restart}>
              <Icon name="reload" />
            </Button>
          )}
          {view !== null && view.url !== "" && !stopped && (
            <a className="button button--icon" href={view.url} target="_blank" rel="noopener noreferrer" title="Open in the browser" aria-label="Open in the browser">
              <Icon name="open" />
            </a>
          )}
          {view !== null && (
            <Button kind="icon" title="Show in the file explorer" onPress={() => onReveal(view.path)}>
              <Icon name="folder" />
            </Button>
          )}
          {/* The narrow list has no room for it. */}
          {slim && known !== undefined && known.loss !== "" && (
            <Acts acts={[{ icon: "drop", label: "Delete", removes: true, held, onPress: () => setDeleting(known.path) }]} />
          )}
          {document.fullscreenEnabled && view !== null && !stopped && (
            <Button kind="icon" title="Full screen" onPress={() => body.current?.requestFullscreen()}>
              <Icon name="full" />
            </Button>
          )}
          {!slim && <LayoutPicker layout={layout} onPick={lay} />}
          <Button kind="icon" title={slim ? "Show the names" : "Narrow list"} onPress={thin}>
            <Icon name="panel" />
          </Button>
          {server?.state === "running" && (
            <Button kind="danger" onPress={() => onRun("stop")}>
              <Icon name="stop" />
              Stop
            </Button>
          )}
        </div>
      </header>
      {/* A click on what is looked at gives it the arrows. */}
      <div ref={body} className="preview__view" tabIndex={-1}>
        {view === null ? (
          <p className="preview__off">Pick what to look at in the list.</p>
        ) : stopped ? (
          <div className="preview__off">
            <p>The server is stopped.</p>
            <Button kind="primary" onPress={restart}>
              <Icon name="play" />
              Start it
            </Button>
          </div>
        ) : (
          <Looked id={id} view={view} kind={known?.kind} />
        )}
      </div>
      {server !== null && (output || stopped) && <AppOutput key={`${server.state} ${server.port}`} id={id} known={server.output} />}
      <Shelf pages={pages} current={view?.path ?? null} app={app} slim={slim} layout={layout} held={held} onPick={onPick} onDelete={setDeleting} />
      {doomed !== undefined && (
        <ConfirmDialog
          title={`Delete “${nameOf(doomed)}”?`}
          yes="Delete"
          no="Cancel"
          onConfirm={() => drop(doomed.path)}
          onClose={() => setDeleting(null)}
        >
          {doomed.loss}
        </ConfirmDialog>
      )}
    </section>
  );
}

/** Beside its name: where a server listens, or how old a file is. */
function Said({ server, at }: { server: AppView | null; at: number }) {
  if (server?.state === "running") return <span className="is-live">Running on :{server.port}</span>;
  if (server !== null) return <span>{server.state === "stopped" ? "Stopped" : "Starting"}</span>;
  return <span>{ago(at)}</span>;
}

/** The thing itself. A page runs on an address of its own: it cannot use the tool. */
function Looked({ id, view, kind }: { id: string; view: View; kind: Page["kind"] | undefined }): ReactNode {
  if (view.url === "") return <TextPage id={id} path={view.path} version={view.version} />;
  if (kind === "picture") {
    return (
      <div className="preview__picture">
        <img src={`${view.url}?v=${encodeURIComponent(view.version)}`} alt={view.path} />
      </div>
    );
  }
  return (
    <iframe
      key={`${view.url} ${view.version}`}
      className="preview__frame"
      title="Page made by the agent"
      src={view.url}
      sandbox="allow-scripts allow-same-origin allow-forms allow-modals allow-popups allow-downloads"
    />
  );
}

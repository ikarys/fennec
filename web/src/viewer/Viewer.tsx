import { useRef } from "react";
import type { Page } from "../api/types";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Grip } from "./Grip";
import { TextPage } from "./TextPage";
import "./Viewer.css";

/** What is shown beside the conversation. */
export interface View {
  path: string;
  /** Its address, "" for a text read through the server. */
  url: string;
  /** Changes when it must be loaded again. */
  version: string;
}

/** Props for {@link Viewer}. */
export interface ViewerProps {
  /** The conversation it belongs to. */
  id: string;
  view: View;
  pages: Page[];
  onPick: (path: string) => void;
  onReload: () => void;
  onClose: () => void;
}

/** Its name for the user. */
const nameOf = (page: Page): string => (page.kind === "app" ? "The app" : page.path);

/** What the agent made, beside the conversation. A page runs on an address of its own: it cannot use the tool. */
export function Viewer({ id, view, pages, onPick, onReload, onClose }: ViewerProps) {
  const body = useRef<HTMLDivElement>(null);
  const known = pages.find((page) => page.path === view.path);
  return (
    <aside className="viewer" aria-label="Page made by the agent">
      <Grip />
      <div className="viewer__bar">
        {known !== undefined && pages.length > 1 ? (
          <select className="viewer__name" aria-label="Page to show" value={view.path} onChange={(event) => onPick(event.target.value)}>
            {pages.map((page) => (
              <option key={page.path} value={page.path}>
                {nameOf(page)}
              </option>
            ))}
          </select>
        ) : (
          <span className="viewer__name">{known === undefined ? view.path : nameOf(known)}</span>
        )}
        <Button kind="icon" title="Reload" onPress={onReload}>
          <Icon name="reload" />
        </Button>
        {document.fullscreenEnabled && (
          <Button kind="icon" title="Full screen" onPress={() => body.current?.requestFullscreen()}>
            <Icon name="full" />
          </Button>
        )}
        <Button kind="icon" title="Close (P)" onPress={onClose}>
          <Icon name="close" />
        </Button>
      </div>
      <div ref={body} className="viewer__body">
        {view.url === "" ? (
          <TextPage id={id} path={view.path} version={view.version} />
        ) : (
          <iframe
            key={`${view.url} ${view.version}`}
            className="viewer__frame"
            title="Page made by the agent"
            src={view.url}
            sandbox="allow-scripts allow-same-origin allow-forms allow-modals allow-popups allow-downloads"
          />
        )}
      </div>
    </aside>
  );
}

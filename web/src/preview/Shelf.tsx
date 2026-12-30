import { useState } from "react";
import type { AppView, Page } from "../api/types";
import { Icon } from "../ui/Icon";
import { age } from "../ui/text";
import { KINDS, nameOf } from "./kinds";
import type { Layout } from "./layouts";
import "./Shelf.css";

/** Props for {@link Shelf}. */
export interface ShelfProps {
  /** Everything there is to look at, in the order of the server. */
  pages: Page[];
  /** Path of what is looked at. */
  current: string;
  app: AppView | null;
  /** Only the drawings: the view takes the room. */
  slim: boolean;
  /** Slim leaves no room for it. */
  layout: Layout;
  onPick: (path: string) => void;
}

/** The list of all that can be looked at: it holds two things or two hundred. */
export function Shelf({ pages, current, app, slim, layout, onPick }: ShelfProps) {
  const [picked, setOnly] = useState<Page["kind"] | null>(null);
  const kinds = [...new Set(pages.map((page) => page.kind))];
  const only = picked !== null && kinds.includes(picked) ? picked : null;
  const shown = pages.filter((page) => only === null || page.kind === only);
  return (
    <aside className={slim ? "shelf shelf--slim" : "shelf"} aria-label="Previews">
      {kinds.length > 1 && (
        <div className="shelf__kinds" role="group" aria-label="Kind">
          <button type="button" aria-pressed={only === null} onClick={() => setOnly(null)}>
            All {pages.length}
          </button>
          {kinds.map((kind) => (
            <button
              key={kind}
              type="button"
              aria-pressed={only === kind}
              title={KINDS[kind].label}
              aria-label={KINDS[kind].label}
              onClick={() => setOnly(kind)}
            >
              <Icon name={KINDS[kind].icon} />
            </button>
          ))}
        </div>
      )}
      <div className={slim || layout === "list" ? "shelf__list" : `shelf__list shelf__list--icons shelf__list--${layout}`}>
        {shown.map((page) => (
          <button
            key={page.path}
            type="button"
            className="shelf__item"
            aria-pressed={page.path === current}
            title={nameOf(page)}
            onClick={() => onPick(page.path)}
          >
            {page.kind === "picture" ? <img src={page.url} alt="" loading="lazy" /> : <Icon name={KINDS[page.kind].icon} />}
            <span>
              {/* The end of a path tells files apart: the start is cut. */}
              <bdi>{nameOf(page)}</bdi>
            </span>
            {page.kind === "app" && app?.state === "running" ? (
              <small className="is-live">:{app.port}</small>
            ) : (
              <small>{page.kind === "app" ? "" : age(page.at)}</small>
            )}
          </button>
        ))}
      </div>
    </aside>
  );
}

import type { ReactNode } from "react";
import type { Search, Tree } from "../api/types";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Grip } from "./Grip";
import "./Side.css";

/** What the tree can be narrowed to. */
const ONLY = [
  { only: null, label: "All" },
  { only: "you", label: "Your turn" },
  { only: "working", label: "Working" },
  { only: "archived", label: "Archived" },
] as const;

/** Props for {@link Side}. */
export interface SideProps {
  /** `null` until it is read. */
  tree: Tree | null;
  search: Search;
  onSearch: (search: Search) => void;
  onNew: () => void;
  /** Folds the bar. */
  onFold: () => void;
  /** The tree itself. */
  children: ReactNode;
  /** What stays at the bottom. */
  foot: ReactNode;
}

/** The sessions: what is looked for, the tree, and what stays in sight under it. */
export function Side({ tree, search, onSearch, onNew, onFold, children, foot }: SideProps) {
  return (
    <aside className="side" aria-label="Sessions">
      <div className="side__top">
        <label className="find">
          <Icon name="search" />
          <input
            type="text"
            autoComplete="off"
            placeholder="Find a session"
            title="Words of a title or of what was said, and days: today, yesterday, 28/12"
            aria-label="Find a session"
            value={search.find}
            onChange={(event) => onSearch({ ...search, find: event.target.value })}
          />
          {search.find !== "" && (
            <button type="button" title="Clear" aria-label="Clear" onClick={() => onSearch({ ...search, find: "" })}>
              <Icon name="close" />
            </button>
          )}
        </label>
        <Button kind="icon" title="New session (N)" onPress={onNew}>
          <Icon name="plus" />
        </Button>
        <Button kind="icon" title="Hide the sessions (B)" onPress={onFold}>
          <Icon name="panelLeft" />
        </Button>
      </div>
      <div className="only" role="group" aria-label="Show">
        {ONLY.map(({ only, label }) => {
          const count = only === null || only === "archived" ? 0 : (tree?.[only] ?? 0);
          return (
            <button key={label} type="button" aria-pressed={search.only === only} onClick={() => onSearch({ ...search, only })}>
              {label}
              {count > 0 && <em className={`only__count--${only}`}>{count}</em>}
            </button>
          );
        })}
      </div>
      <nav className="tree" aria-label="Projects">
        {children}
      </nav>
      <div className="side__foot">{foot}</div>
      <Grip />
    </aside>
  );
}

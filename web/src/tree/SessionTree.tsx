import { useEffect, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import type { Arrangement } from "../api/client";
import type { Branch, Entry, Group, Stem, Tree } from "../api/types";
import { SessionActs } from "../care/SessionActs";
import type { Keep } from "../care/SessionActs";
import { Acts } from "../ui/Acts";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { ProjectMark } from "../ui/Flair";
import { Icon } from "../ui/Icon";
import { NameField } from "../ui/NameField";
import { BranchLine, Sum } from "./BranchLine";
import { SpentButton } from "./SpentButton";
import { Leaf } from "./Leaf";
import { useDrag } from "./useDrag";
import type { Folds } from "./useFolds";
import "./SessionTree.css";

/** Where a new session goes. */
export interface Place {
  /** The user's folder, "" for none. */
  folder: string;
  label: string;
  /** A group of this project, "" for none. */
  group: string;
}

/** Props for {@link SessionTree}. */
export interface SessionTreeProps {
  tree: Tree;
  folds: Folds;
  /** The open session. */
  current: string | null;
  /** The one at the side the user is not in, `null` without any. */
  other: { id: string; at: "left" | "right" } | null;
  /** Opens a session, at a message when words were found there. */
  onOpen: (id: string, at?: number) => void;
  /** Opens a session beside the open one. */
  onBeside: (id: string) => void;
  onNew: (place: Place) => void;
  onArrange: (what: Arrangement, body: object) => Promise<unknown>;
  /** The same for a name being typed. A refusal is thrown: its field shows it. */
  onName: (what: Arrangement, body: object) => Promise<unknown>;
  /** Takes a project out of Fennec, with its sessions. */
  onRemove: (project: string) => Promise<unknown>;
  /** Puts a session in a group of its project, "" for none. */
  onFile: (id: string, group: string) => Promise<unknown>;
  /** Puts a session under another one. */
  onUnder: (id: string, above: string) => Promise<unknown>;
  /** What keeps the sessions in order. */
  keep: Keep;
}

/** The sessions under their project, in the groups the user made. Everything the mouse moves, the keyboard does too. */
export function SessionTree({ tree, folds, current, other, onOpen, onBeside, onNew, onArrange, onName, onRemove, onFile, onUnder, keep }: SessionTreeProps) {
  const [naming, setNaming] = useState<{ project: string; was: string } | null>(null);
  /** The session whose name is being typed. */
  const [titling, setTitling] = useState("");
  /** The project about to be removed. */
  const [removing, setRemoving] = useState("");
  const drag = useDrag(({ project: key, session }, { project, group, above, after }) => {
    if (session === null) return onArrange("projects/place", { key, beside: project, after });
    return above === "" ? onFile(session, group) : onUnder(session, above);
  });
  // Follows the open session when it changes, never while the user scrolls.
  useEffect(() => {
    document.querySelector(".leaf[aria-current]")?.scrollIntoView({ block: "nearest" });
  }, [current]);

  /** Alt and an arrow: the project goes past its neighbour. */
  const shift = (key: string) => (event: KeyboardEvent): void => {
    const step = event.altKey ? { ArrowUp: -1, ArrowDown: 1 }[event.key] : undefined;
    if (step === undefined) return;
    event.preventDefault();
    const beside = tree.projects[tree.projects.findIndex((one) => one.key === key) + step];
    if (beside !== undefined) void onArrange("projects/place", { key, beside: beside.key, after: step > 0 });
  };
  const leaf = (project: string, entry: Entry, heads = false, sum?: ReactNode) => {
    const { id, title, care } = entry;
    if (titling === id) {
      return (
        <div className="tree__naming">
          <NameField label="Session name" initial={title} onName={(name) => keep.rename(id, name)} onClose={() => setTitling("")} />
        </div>
      );
    }
    return (
      <div className="leafline">
        <Leaf
          entry={entry}
          current={id === current}
          beside={id === other?.id ? other.at : null}
          serves={id === tree.serving}
          onOpen={onOpen}
          onBeside={onBeside}
          handle={drag.handle({ project, session: id, heads })}
        >
          {sum}
        </Leaf>
        <span className="leafline__acts">
          <Acts acts={[{ icon: "split", label: "Open beside", onPress: () => onBeside(id) }]} />
          <SessionActs id={id} title={title} care={care} keep={keep} onRename={() => setTitling(id)} />
        </span>
      </div>
    );
  };
  const stemsOf = (project: string, group: string, sessions: Stem[]) =>
    sessions.map((stem) => {
      const { id, title, under, holds } = stem;
      const heads = under.length > 0;
      const open = tree.narrowed || !folds.has(id);
      return (
        <li key={id} className="stem" {...drag.zone(project, group, id)}>
          {heads && (
            <button
              type="button"
              className="stem__fold"
              aria-expanded={open}
              aria-label={`Sessions under ${title || "Untitled"}`}
              onClick={() => folds.fold(id)}
            >
              <Icon name="chevron" />
            </button>
          )}
          {leaf(project, stem, heads, heads && !open && <Sum holds={holds} />)}
          {heads && open && (
            <ul>
              {under.map((entry) => (
                <li key={entry.id}>{leaf(project, entry)}</li>
              ))}
            </ul>
          )}
        </li>
      );
    });
  /** The sessions of a branch. The old ones are folded under the others, but for the ones on the screen. */
  const stems = (project: string, group: string, sessions: Stem[]) => {
    const old = sessions.filter(({ older }) => older);
    // The other way round: these start folded, and what is kept is that they were opened.
    const path = `${project}\n${group}\nolder`;
    const open = folds.has(path);
    const isHere = ({ id, under }: Stem): boolean => [id, ...under.map((entry) => entry.id)].some((one) => one === current || one === other?.id);
    return (
      <>
        {stemsOf(project, group, sessions.filter(({ older }) => !older))}
        {old.length > 0 && (
          <li>
            <button type="button" className="tree__older" aria-expanded={open} onClick={() => folds.fold(path)}>
              <Icon name="chevron" />
              {old.length} older
            </button>
          </li>
        )}
        {stemsOf(project, group, open ? old : old.filter(isHere))}
      </>
    );
  };
  const nameField = (project: string, was: string) => (
    <div className="tree__naming">
      <NameField
        label="Group name"
        initial={was}
        onName={(name) =>
          was === "" ? onName("groups", { project, name }) : onName("groups/rename", { project, name: was, to: name })
        }
        onClose={() => setNaming(null)}
      />
    </div>
  );

  const groupOf = ({ key, folder, label }: Branch) => ({ name, holds, sessions }: Group) => {
    // No name holds a line break: a group is never mistaken for a project.
    const path = `${key}\n${name}`;
    const open = tree.narrowed || !folds.has(path);
    return (
      <li key={name} className="tree__group" {...drag.zone(key, name)}>
        {naming?.project === key && naming.was === name ? (
          nameField(key, name)
        ) : (
          <BranchLine
            open={open}
            holds={holds}
            onFold={() => folds.fold(path)}
            acts={[
              { icon: "edit", label: `Rename ${name}`, onPress: () => setNaming({ project: key, was: name }) },
              {
                icon: "close",
                label: `Remove the group ${name}, keep its sessions`,
                removes: true,
                onPress: () => void onArrange("groups/remove", { project: key, name }),
              },
              { icon: "plus", label: `New session in ${name}`, onPress: () => onNew({ folder, label, group: name }) },
            ]}
          >
            <span>{name}</span>
          </BranchLine>
        )}
        {open && <ul>{stems(key, name, sessions)}</ul>}
      </li>
    );
  };

  if (tree.projects.length === 0) return <p className="tree__empty">{tree.empty}</p>;
  return tree.projects.map((branch) => {
    const { key, folder, label, mark, pinned, archived, leaving, holds, spent, groups, sessions } = branch;
    const open = tree.narrowed || !folds.has(key);
    return (
      <section key={key} className="tree__project" data-hue={mark.hue} aria-label={label} {...drag.zone(key, "")}>
        <BranchLine
          open={open}
          holds={holds}
          first={spent.counts.length > 0 ? <SpentButton project={label} spent={spent} /> : undefined}
          title={`${folder || label}\nDrag it, or Alt with an arrow, to move it`}
          onFold={() => folds.fold(key)}
          onKeyDown={shift(key)}
          handle={drag.handle({ project: key, session: null })}
          acts={[
            {
              icon: "folderPlus",
              label: `New group in ${label}`,
              onPress: () => {
                folds.fold(key, true);
                setNaming({ project: key, was: "" });
              },
            },
            { icon: "plus", label: `New session in ${label}`, onPress: () => onNew({ folder, label, group: "" }) },
            {
              icon: "pin",
              label: pinned ? `Unpin ${label}` : `Keep ${label} at the top`,
              on: pinned,
              onPress: () => void onArrange("projects/pin", { key, on: !pinned }),
            },
            archived
              ? { icon: "unarchive", label: `Take ${label} out of the archive`, onPress: () => void onArrange("projects/archive", { key, on: false }) }
              : { icon: "archive", label: `Archive ${label}`, held: leaving.held, onPress: () => void onArrange("projects/archive", { key, on: true }) },
            { icon: "drop", label: `Remove ${label} from Fennec`, removes: true, held: leaving.held, onPress: () => setRemoving(key) },
          ]}
        >
          <ProjectMark mark={mark} />
          <span>{label}</span>
        </BranchLine>
        {open && (
          <ul>
            {stems(key, "", sessions)}
            {naming?.project === key && naming.was === "" && <li className="tree__group">{nameField(key, "")}</li>}
            {groups.map(groupOf(branch))}
          </ul>
        )}
        {removing === key && (
          <ConfirmDialog
            title={`Remove “${label}” from Fennec?`}
            yes="Remove"
            no="Cancel"
            onConfirm={() => onRemove(key)}
            onClose={() => setRemoving("")}
          >
            {leaving.loss}
          </ConfirmDialog>
        )}
      </section>
    );
  });
}

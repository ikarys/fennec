import type { ReactNode } from "react";
import type { Entry, Recent, Tone } from "../api/types";
import { CloseSide } from "../split/CloseSide";
import type { Place } from "../tree/SessionTree";
import { ProjectMark } from "../ui/Flair";
import { Icon } from "../ui/Icon";
import { StateIcon } from "../ui/StateIcon";
import { ago } from "../ui/text";
import "./Home.css";

/** Props for {@link Home}. */
export interface HomeProps {
  /** Where it will work. */
  place: Place;
  /** The folders to start from again. */
  recent: Recent[];
  /** The sessions that wait for the user. */
  waiting: Entry[];
  /** The other ones, to go on with. */
  lately: Entry[];
  /** Works there. */
  onPlace: (place: Place) => void;
  /** Picks another folder. */
  onPick: () => void;
  /** Makes a new project folder and starts there. */
  onNewProject: () => void;
  /** Opens a session. */
  onOpen: (id: string) => void;
  /** Gives its room to the session beside. Absent when it is alone. */
  onClose?: () => void;
}

/** Props for {@link Row}. */
interface RowProps {
  drawing: ReactNode;
  name: string;
  /** What is said of it, beside its name. */
  note?: string;
  /** At the end of the line. */
  end?: string;
  /** Whether it is the one chosen, for one that can be. */
  on?: boolean;
  /** What its state means for the user, for a session. */
  tone?: Tone;
  onPress: () => void;
}

/** One line to press. */
function Row({ drawing, name, note, end, on, tone, onPress }: RowProps) {
  return (
    <li>
      <button type="button" aria-pressed={on} data-tone={tone} onClick={onPress}>
        {drawing}
        <b>{name}</b>
        <span className="home__note">{note}</span>
        <small>{end}</small>
      </button>
    </li>
  );
}

/** Props for {@link Sessions}. */
interface SessionsProps {
  name: string;
  sessions: Entry[];
  onOpen: (id: string) => void;
}

/** Sessions to open, under their heading. Nothing without any. */
function Sessions({ name, sessions, onOpen }: SessionsProps) {
  if (sessions.length === 0) return null;
  return (
    <>
      <h3>{name}</h3>
      <ul aria-label={name}>
        {sessions.map(({ id, title, standing, hint, project, updated }) => (
          <Row
            key={id}
            drawing={<StateIcon sign={standing.sign} label={standing.label} />}
            name={title || "Untitled"}
            note={hint || project}
            end={hint ? `${project} · ${ago(updated)}` : ago(updated)}
            tone={standing.tone}
            onPress={() => onOpen(id)}
          />
        ))}
      </ul>
    </>
  );
}

/** A new request: where it goes, and what waits for the user meanwhile. */
export function Home({ place, recent, waiting, lately, onPlace, onPick, onNewProject, onOpen, onClose }: HomeProps) {
  const { folder, label, group } = place;
  const known = recent.find((one) => one.folder === folder || one.path === folder);
  return (
    <section className="home">
      <h2>New request</h2>
      {onClose !== undefined && (
        <span className="home__close">
          <CloseSide onClose={onClose} />
        </span>
      )}
      <p className="home__lede">
        Say what you want below. Fennec works on a private copy: your files change only when you accept.
        {group !== "" && ` It will be kept in ${group}.`}
      </p>
      <h3>Where</h3>
      <ul>
        <Row
          drawing={<Icon name="file" />}
          name="No folder"
          note="starts from nothing"
          on={folder === ""}
          onPress={() => onPlace({ folder: "", label: "", group: "" })}
        />
        {folder !== "" && known === undefined && (
          <Row drawing={<Icon name="folder" />} name={label} note={folder} on onPress={() => onPlace(place)} />
        )}
        {recent.map((one) => (
          <Row
            key={one.key}
            drawing={<ProjectMark mark={one.mark} />}
            name={one.label}
            note={one.path}
            end={ago(one.at)}
            on={one === known}
            // The group of the one that is chosen already stays.
            onPress={() => onPlace(one === known ? place : { folder: one.folder, label: one.label, group: "" })}
          />
        ))}
        <Row
          drawing={<Icon name="folderPlus" />}
          name="New project…"
          note="makes a new folder, then starts there"
          onPress={onNewProject}
        />
        <Row drawing={<Icon name="plus" />} name="Another folder…" onPress={onPick} />
      </ul>
      <Sessions name="Waiting for you" sessions={waiting} onOpen={onOpen} />
      <Sessions name="Go on with" sessions={lately} onOpen={onOpen} />
    </section>
  );
}

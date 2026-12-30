import { Fragment } from "react";
import type { Place } from "../tree/SessionTree";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import "./Home.css";

const KEYS = [
  ["j k", "Next and previous session (arrows too)"],
  ["i", "Write in the line below; Esc comes back to the keys"],
  ["/", "Commands: yours, the ones of the project, and a few of Fennec"],
  ["n", "New request, in the folder of the open session"],
  ["l r p f t w", "Chat, Result, Preview, Files, Tasks and Workflow of the open session"],
  ["g a c s h", "Go, Accept, Commit, Stop, hand over: the key selects the button, Enter confirms"],
  ["1 2 3", "Pick a ready answer, Enter submits"],
  ["d", "Discard, after asking"],
  ["alt ↑ ↓", "On a project: move it. A session changes group from the list under its title"],
] as const;

/** Props for {@link Home}. */
export interface HomeProps {
  /** Where it will work. */
  place: Place;
  /** Picks another folder. */
  onPick: () => void;
  /** Works on no file. */
  onNowhere: () => void;
}

/** A new request: where it goes, what will happen, and the keys. */
export function Home({ place: { folder, group }, onPick, onNowhere }: HomeProps) {
  return (
    <section className="home">
      <h2>New request</h2>
      <p className="home__lede">
        {folder === "" ? "It will start from nothing. " : `It will work on a private copy of ${folder}. `}
        {group !== "" && `It will be kept in ${group}. `}
        When it is clear, hand it over and leave: it calls you when it is finished, blocked or off track.
      </p>
      <div className="home__where">
        <Button kind="plain" title="New request in a folder you pick" onPress={onPick}>
          <Icon name="folder" />
          Pick a folder
        </Button>
        {folder !== "" && (
          <Button kind="quiet" onPress={onNowhere}>
            Start from nothing
          </Button>
        )}
      </div>
      <h3>Keys, when you are not writing</h3>
      <dl className="home__keys">
        {KEYS.map(([keys, what]) => (
          <Fragment key={keys}>
            <dt>
              {keys.split(" ").map((key) => (
                <kbd key={key}>{key}</kbd>
              ))}
            </dt>
            <dd>{what}</dd>
          </Fragment>
        ))}
      </dl>
    </section>
  );
}

import { Fragment } from "react";
import "./Home.css";

const KEYS = [
  ["j k", "Next and previous item (arrows too)"],
  ["/", "Write in the line above; Esc comes back to the keys"],
  ["n", "New request"],
  ["p", "Show or hide the page it made"],
  ["l t", "Open the log, the task list"],
  ["g a c s h", "Go, Accept, Commit, Stop, hand over: the key selects the button, Enter confirms"],
  ["1 2 3", "Pick a ready answer, Enter submits"],
  ["d", "Discard, after asking"],
] as const;

/** Props for {@link Home}. */
export interface HomeProps {
  /** Where it will work, "" for nowhere. */
  folder: string;
}

/** A new request: what will happen, and the keys. */
export function Home({ folder }: HomeProps) {
  return (
    <section className="home">
      <h2>New request</h2>
      <p className="home__lede">
        {folder === ""
          ? "It will start from nothing: pick a project above or a folder to work on your files. "
          : `It will work on a private copy of ${folder}. `}
        When it is clear, hand it over and leave: it calls you when it is finished, blocked or off track.
      </p>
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

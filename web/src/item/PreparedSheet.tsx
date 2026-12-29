import { useRef, useState } from "react";
import type { Item, Prepared } from "../api/types";
import { open } from "../app/useAddress";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { Markdown } from "../ui/Markdown";
import type { ItemPageProps } from "./ItemPage";
import "./PreparedSheet.css";

/** Props for {@link PreparedSheet}. */
export interface PreparedSheetProps {
  prepared: Prepared;
  act: ItemPageProps["act"];
}

/** A session another one prepared. Nothing runs until the user starts it, with the request as they want it. */
export function PreparedSheet({ prepared, act }: PreparedSheetProps) {
  const [request, setRequest] = useState(prepared.request);
  const [knows, setKnows] = useState(prepared.knows);
  // What is written goes before anything else: a start never leaves without the last words.
  const kept = useRef<Promise<unknown>>(Promise.resolve(true));
  const sent = useRef(prepared.request);
  const keep = (facts: string[]): Promise<unknown> => {
    sent.current = request;
    kept.current = kept.current.then(() => act("prepared", { request, knows: facts }));
    return kept.current;
  };
  const drop = (at: number): Promise<unknown> => {
    const left = knows.toSpliced(at, 1);
    setKnows(left);
    return keep(left);
  };
  return (
    <section className="prepared">
      <div className="prepared__bar">
        <Button
          kind="primary"
          hot="g"
          onPress={async () => {
            if ((await kept.current) === true) await act("start");
          }}
        >
          <Icon name="play" />
          Start
        </Button>
        <Button
          kind="danger"
          onPress={async () => {
            if ((await act("remove")) === true) open(prepared.from);
          }}
        >
          <Icon name="drop" />
          Remove
        </Button>
      </div>
      <textarea
        id="request"
        aria-label="Request"
        placeholder="Say what you want done"
        value={request}
        onChange={(event) => setRequest(event.target.value)}
        onBlur={() => request !== sent.current && void keep(knows)}
      />
      <h3>It already knows</h3>
      <ul>
        <li>
          <Icon name="talk" />
          <button type="button" title="Open the session that prepared this one" onClick={() => open(prepared.from)}>
            {prepared.from_title || "Untitled"}
          </button>
        </li>
        {knows.map((fact, at) => (
          <li key={`${at} ${fact}`}>
            <Icon name="check" />
            <Markdown text={fact} inline />
            <Button kind="icon" title={`Leave out: ${fact}`} onPress={() => drop(at)}>
              <Icon name="close" />
            </Button>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Props for {@link Beside}. */
export interface BesideProps {
  session: NonNullable<Item["beside"]>;
  /** Starts it, without leaving this one. */
  onStart: (id: string) => Promise<unknown>;
}

/** The session this one prepared, until it starts. */
export function Beside({ session: { id, title, group }, onStart }: BesideProps) {
  return (
    <div className="beside">
      <Icon name="play" />
      <p>
        Session prepared{group !== "" && ` in ${group}`}
        <b>{title}</b>
      </p>
      <Button kind="quiet" onPress={() => open(id)}>
        Read
      </Button>
      <Button kind="plain" onPress={() => onStart(id)}>
        Start
      </Button>
    </div>
  );
}

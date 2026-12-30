import { useEffect, useRef, useState } from "react";
import type { Item, Prepared } from "../api/types";
import { open } from "../app/useAddress";
import { Button } from "../ui/Button";
import { Card, CardPart } from "../ui/Card";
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
  const saving = useRef<Promise<unknown>>(Promise.resolve());
  const saved = useRef({ request, knows });
  const keep = (facts: string[]): Promise<unknown> => {
    const wanted = { request, knows: facts };
    saving.current = saving.current.then(async () => {
      if ((await act("prepared", wanted)) === true) saved.current = wanted;
    });
    return saving.current;
  };
  const isSaved = (): boolean => saved.current.request === request && saved.current.knows === knows;
  // "Back" takes the page away without leaving the field first.
  const leave = useRef(() => {});
  leave.current = () => void (isSaved() || keep(knows));
  useEffect(() => () => leave.current(), []);
  const drop = (at: number): Promise<unknown> => {
    const left = knows.toSpliced(at, 1);
    setKnows(left);
    return keep(left);
  };
  return (
    <Card
      icon="play"
      title="New session, ready to start"
      calls
      footer={
        <>
          <Button
            kind="primary"
            hot="g"
            onPress={async () => {
              await saving.current;
              if (!isSaved()) await keep(knows);
              if (isSaved()) await act("start");
            }}
          >
            <Icon name="play" />
            Start
          </Button>
          <Button
            kind="danger"
            onPress={async () => {
              if ((await act("remove")) !== true) return;
              saved.current = { request, knows };
              open(prepared.from || null);
            }}
          >
            <Icon name="drop" />
            Remove
          </Button>
        </>
      }
    >
      <p className="prepared__from">
        Prepared from{" "}
        {prepared.from === "" ? (
          prepared.from_title || "Untitled"
        ) : (
          <button type="button" title="Open the session that prepared this one" onClick={() => open(prepared.from)}>
            {prepared.from_title || "Untitled"}
          </button>
        )}
        . Nothing runs until you start it.
      </p>
      <CardPart title="Your request" note="you can change it">
        <textarea
          id="request"
          className="prepared__request"
          aria-label="Request"
          placeholder="Say what you want done"
          value={request}
          onChange={(event) => setRequest(event.target.value)}
          onBlur={() => !isSaved() && void keep(knows)}
        />
      </CardPart>
      {knows.length > 0 && (
        <CardPart title="Told with it" note="it sees nothing else of the other session">
          <ul className="prepared__facts">
            {knows.map((fact, at) => (
              <li key={`${at} ${fact}`}>
                <Markdown text={fact} inline />
                <Button kind="icon" title={`Leave out: ${fact}`} onPress={() => drop(at)}>
                  <Icon name="close" />
                </Button>
              </li>
            ))}
          </ul>
        </CardPart>
      )}
    </Card>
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

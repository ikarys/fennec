import { useId, useState } from "react";
import type { SubmitEvent } from "react";
import type { Keep } from "../api/types";
import { Acts } from "../ui/Acts";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import "../ui/Field.css";
import "./Keeps.css";

/** Keeps a proposed fact in the words of the user, or drops it when there are none. Resolves to whether it was done. */
export type KeepFact = (offer: string, keep: Pick<Keep, "place" | "text"> | null) => Promise<boolean>;

/** What the agent proposes to keep for the next sessions. It asks until the user answers, then it is one quiet line. To leave it there keeps nothing. */
export function Keeps({ keeps, onKeep }: { keeps: Keep[]; onKeep: KeepFact }) {
  const kept = keeps.filter((keep) => keep.kept);
  const asked = keeps.filter((keep) => !keep.kept);
  return (
    <>
      {kept.map(({ place, label, text }) => (
        <p key={`${place} ${text}`} className="kept">
          <Icon name="check" />
          Kept for {label}: {text}
        </p>
      ))}
      {asked.length > 0 && (
        <section className="keeps" aria-label="To keep for the next sessions">
          <h3>
            <Icon name="pin" />
            Remember this in your next sessions?
          </h3>
          <ul>
            {asked.map((keep) => (
              <Line key={`${keep.place} ${keep.text}`} keep={keep} onKeep={onKeep} />
            ))}
          </ul>
        </section>
      )}
    </>
  );
}

/** One fact that waits for the user. */
function Line({ keep, onKeep }: { keep: Keep; onKeep: KeepFact }) {
  const { place, label, text } = keep;
  const [editing, setEditing] = useState(false);
  if (editing) return <Correct keep={keep} onKeep={onKeep} onClose={() => setEditing(false)} />;
  return (
    <li>
      <p>
        {text} <small>for {label}</small>
      </p>
      <Button kind="primary" onPress={() => onKeep(text, { place, text })}>
        Keep
      </Button>
      <Acts
        acts={[
          { icon: "edit", label: "Correct it first", onPress: () => setEditing(true) },
          { icon: "close", label: "Do not keep it", onPress: () => void onKeep(text, null) },
        ]}
      />
    </li>
  );
}

/** A fact the user says in their own words, or for something else, before it is kept. */
function Correct({ keep: { place, text }, onKeep, onClose }: { keep: Keep; onKeep: KeepFact; onClose: () => void }) {
  const places = useId();
  const send = async (event: SubmitEvent<HTMLFormElement>): Promise<void> => {
    event.preventDefault();
    const typed = new FormData(event.currentTarget);
    const kept = await onKeep(text, { place: String(typed.get("place")), text: String(typed.get("text")) });
    if (kept) onClose();
  };
  return (
    <li>
      <form
        onSubmit={(event) => void send(event)}
        onKeyDown={(event) => {
          if (event.key !== "Escape") return;
          // It closes this line, and nothing else on the page.
          event.stopPropagation();
          onClose();
        }}
      >
        <input className="field" name="place" aria-label="Keep it for" title="me, project, or a subject" defaultValue={place} list={places} required autoComplete="off" />
        <datalist id={places}>
          <option value="me">Every session</option>
          <option value="project">The sessions of this folder</option>
        </datalist>
        <input className="field" name="text" aria-label="What to keep" defaultValue={text} required autoFocus autoComplete="off" />
        <button type="submit" className="button button--primary">
          Keep
        </button>
        <Acts acts={[{ icon: "close", label: "Cancel", onPress: onClose }]} />
      </form>
    </li>
  );
}

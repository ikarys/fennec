import { useId, useState } from "react";
import type { SubmitEvent } from "react";
import * as api from "../api/settings";
import type { MemoryEdit, MemoryFact, MemorySheet } from "../api/settings-types";
import { Acts } from "../ui/Acts";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { Field } from "../ui/Field";
import { Icon } from "../ui/Icon";
import { ago } from "../ui/text";
import { useSettings } from "./useSettings";
import "./MemorySection.css";

/** Makes a change. Gives whether it was accepted. */
type Change = (edit: MemoryEdit) => Promise<boolean>;

/** What the user keeps from one session to the next, all of it in sight and theirs to change. */
export function MemorySection({ onOpen }: { onOpen: (id: string) => void }) {
  const { value, error, change } = useSettings(api.getMemory);
  if (value === null) return <p>{error || "Reading the memory"}</p>;
  const edit: Change = (what) => change(() => api.editMemory(what));
  const names = value.sheets.map((sheet) => sheet.name);
  return (
    <section className="memory" aria-label="Memory">
      <p>What your next sessions know from the start. An agent can only propose: nothing comes here without your word.</p>
      {value.sheets.length > 0 && <p>{value.cost}</p>}
      <Add names={names} onAdd={edit} />
      {error !== "" && (
        <p role="alert" className="tone--bad">
          {error}
        </p>
      )}
      {value.sheets.length === 0 && <p>Nothing is kept yet. Write a fact above, type /remember in a session, or tick old ones in Sessions to find what to keep from them. You can then correct, move or forget each one here.</p>}
      {value.sheets.map((sheet) => (
        <Sheet key={sheet.name} sheet={sheet} names={names} onChange={edit} onOpen={onOpen} />
      ))}
    </section>
  );
}

/** Writes a fact down. */
function Add({ names, onAdd }: { names: string[]; onAdd: Change }) {
  const places = useId();
  const add = async (event: SubmitEvent<HTMLFormElement>): Promise<void> => {
    event.preventDefault();
    const form = event.currentTarget;
    const typed = new FormData(form);
    // What was refused stays, to be corrected.
    if (await onAdd({ do: "add", place: String(typed.get("place")), text: String(typed.get("text")) })) form.reset();
  };
  return (
    <form className="memory__add" aria-label="Keep a fact" onSubmit={(event) => void add(event)}>
      <input className="field" name="place" aria-label="What it is about" placeholder="me, ~/folder or a subject" list={places} required autoComplete="off" />
      <datalist id={places}>
        {[...new Set(["me", ...names])].map((name) => (
          <option key={name} value={name} />
        ))}
      </datalist>
      <input className="field" name="text" aria-label="The fact" placeholder="What to remember" required autoComplete="off" />
      <button type="submit" className="act" title="Keep it" aria-label="Keep it">
        <Icon name="plus" />
      </button>
    </form>
  );
}

/** Props for {@link Sheet}. */
interface SheetProps {
  sheet: MemorySheet;
  /** Every sheet, to move a fact to. */
  names: string[];
  onChange: Change;
  onOpen: (id: string) => void;
}

/** All that is kept about one thing. */
function Sheet({ sheet: { name, label, note, about, facts }, names, onChange, onOpen }: SheetProps) {
  const [forgetting, setForgetting] = useState(false);
  return (
    <>
      <h2>
        {label} <small>{note}</small>
        <Acts acts={[{ icon: "drop", label: `Forget all about ${label}`, removes: true, onPress: () => setForgetting(true) }]} />
      </h2>
      {about !== null && <Field label={`What ${label} covers`} value={about} placeholder="What it covers, for the agent to know when to read it" onSave={(typed) => onChange({ do: "describe", name, about: typed })} />}
      <ul>
        {facts.map((fact) => (
          <Fact key={fact.id} fact={fact} names={names.filter((other) => other !== name)} onChange={onChange} onOpen={onOpen} />
        ))}
      </ul>
      {forgetting && (
        <ConfirmDialog title={`Forget all about ${label}?`} yes="Forget" no="Cancel" onConfirm={() => onChange({ do: "forget_sheet", name })} onClose={() => setForgetting(false)}>
          Your next sessions will not know it. This cannot be undone.
        </ConfirmDialog>
      )}
    </>
  );
}

/** One thing that is kept: its words are changed in place. */
function Fact({ fact: { id, text, at, from }, names, onChange, onOpen }: { fact: MemoryFact } & Omit<SheetProps, "sheet">) {
  const [moving, setMoving] = useState(false);
  const move = async (place: string): Promise<void> => {
    if (await onChange({ do: "move", id, place })) setMoving(false);
  };
  return (
    <li>
      <Field long label="Fact" value={text} onSave={(typed) => onChange({ do: "amend", id, text: typed })} />
      {moving ? (
        <Field autoFocus label="Move it to" value="" placeholder="me, ~/folder or a subject" among={names} onSave={move} />
      ) : (
        from !== null && (
          <button type="button" className="memory__from" title={`From “${from.title}”`} onClick={() => onOpen(from.id)}>
            {from.title}
          </button>
        )
      )}
      <time>{ago(at)}</time>
      <Acts
        acts={[
          { icon: "folder", label: "Move it", on: moving, onPress: () => setMoving(!moving) },
          { icon: "drop", label: "Forget it", removes: true, onPress: () => void onChange({ do: "forget", id }) },
        ]}
      />
    </li>
  );
}

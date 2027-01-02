import { useEffect, useState } from "react";
import * as api from "../api/settings";
import type { StorageRow, Toll } from "../api/settings-types";
import { openFactory } from "../app/useAddress";
import { useAttempt } from "../app/useAttempt";
import { Button } from "../ui/Button";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { Icon } from "../ui/Icon";
import { SessionTable } from "./SessionTable";
import { useSettings } from "./useSettings";
import "./SessionsSection.css";

/** Props for {@link SessionsSection}. */
export interface SessionsSectionProps {
  /** Goes to a session. */
  onOpen: (id: string) => void;
  /** These sessions may be gone. */
  onRemoved: (ids: string[]) => void;
}

/** How many sessions there are and what they take, with what can be done to several at once. */
export function SessionsSection({ onOpen, onRemoved }: SessionsSectionProps) {
  const { value, error, change } = useSettings(api.getStorage);
  const { error: refused, attempt } = useAttempt();
  const [archived, setArchived] = useState(false);
  const [ticked, setTicked] = useState<string[]>([]);
  const [toll, setToll] = useState<Toll | null>(null);
  const [removing, setRemoving] = useState(false);
  useEffect(() => {
    // What was said of other ones must not be read for these.
    setToll(null);
    if (ticked.length === 0) return;
    let left = false;
    void api.getToll(ticked).then(
      (read) => !left && setToll(read),
      () => undefined,
    );
    return () => {
      left = true;
    };
  }, [ticked]);
  if (value === null) return <p>{error || "Weighing the sessions"}</p>;

  const rows = value.rows.filter((row: StorageRow) => !archived || row.archived);
  /** Only what is in sight can be ticked: nothing goes unseen. */
  const show = (only: boolean): void => {
    setArchived(only);
    setTicked([]);
  };
  const clean = async (what: "archive" | "remove"): Promise<void> => {
    if (!(await change(() => api.cleanSessions(what, ticked)))) return;
    if (what === "remove") onRemoved(ticked);
    setTicked([]);
  };
  const learn = async (): Promise<void> => {
    const started = await attempt(() => api.learnFrom(ticked));
    if (started !== undefined) onOpen(started);
  };
  const trouble = error || refused || value.said;
  return (
    <section className="storage" aria-label="Sessions">
      <div className="storage__sum">
        <b>{value.count}</b>
        <span>{value.archived}</span>
        <b>{value.size}</b>
        <div role="group" aria-label="Show">
          <button type="button" aria-pressed={!archived} onClick={() => show(false)}>
            All
          </button>
          <button type="button" aria-pressed={archived} onClick={() => show(true)}>
            Archived
          </button>
        </div>
      </div>
      <div className="storage__acts">
        <span aria-live="polite">{toll === null ? "Tick sessions to find what to keep from them, put them away or delete them." : `${toll.count} ticked, frees ${toll.size}`}</span>
        <Button kind="plain" disabled={toll === null} title="An agent reads them and proposes facts for your next sessions" onPress={learn}>
          <Icon name="pin" />
          Find what to keep
        </Button>
        <Button kind="plain" disabled={toll === null} onPress={() => clean("archive")}>
          <Icon name="archive" />
          Archive
        </Button>
        <Button kind="danger" disabled={toll === null} onPress={() => setRemoving(true)}>
          <Icon name="drop" />
          Delete
        </Button>
      </div>
      {trouble !== "" && (
        <p role="alert" className="tone--bad">
          {trouble}
        </p>
      )}
      {rows.length === 0 ? <p>None here.</p> : <SessionTable rows={rows} ticked={ticked} onTick={setTicked} onOpen={onOpen} />}
      {value.foot !== "" && (
        <p>
          {value.foot}{" "}
          <button type="button" className="storage__there" onClick={() => openFactory()}>
            Remove them in the factory
          </button>
        </p>
      )}
      {removing && toll !== null && (
        <ConfirmDialog title={`Delete ${toll.count}?`} yes={`Delete, free ${toll.size}`} no="Cancel" onConfirm={() => clean("remove")} onClose={() => setRemoving(false)}>
          {toll.loss}
        </ConfirmDialog>
      )}
    </section>
  );
}

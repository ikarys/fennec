import { useEffect, useState } from "react";
import { getDiff } from "../api/client";
import type { OpenedFile } from "../api/types";
import { Choice } from "../ui/Choice";
import { DiffLines } from "../ui/DiffLines";
import { reason } from "../ui/text";
import "./Diff.css";

/** Props for {@link Diff}. */
export interface DiffProps {
  /** The conversation. */
  id: string;
  path: string;
  /** Changes with the files: the difference is read again. */
  version: number;
}

/** What changed in a file: all of it, or only what is new. */
export function Diff({ id, path, version }: DiffProps) {
  const [opened, setOpened] = useState<OpenedFile | null>(null);
  const [since, setSince] = useState<string>();
  useEffect(() => {
    let shown = true;
    const show = (read: OpenedFile): void => {
      if (shown) setOpened(read);
    };
    getDiff(id, path, since).then(show, (error: unknown) => show({ diff: reason(error), since: [] }));
    return () => {
      shown = false;
    };
  }, [id, path, since, version]);
  return (
    opened && (
      <>
        {opened.since.length > 0 && (
          <div className="diff-since">
            <Choice label="Changes shown" picks={opened.since} onPick={async (value) => setSince(value)} />
          </div>
        )}
        {opened.diff !== "" && <DiffLines text={opened.diff} />}
      </>
    )
  );
}

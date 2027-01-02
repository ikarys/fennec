import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { getDiff } from "../api/client";
import type { OpenedFile, Remark } from "../api/types";
import { Choice } from "../ui/Choice";
import { Button } from "../ui/Button";
import { DiffLines } from "../ui/DiffLines";
import { Icon } from "../ui/Icon";
import type { DiffRow } from "../ui/diff-rows";
import { reason } from "../ui/text";
import { RemarkField } from "./RemarkField";
import "./Diff.css";

/** Props for {@link Diff}. */
export interface DiffProps {
  /** The conversation. */
  id: string;
  path: string;
  /** Changes with the files: the difference is read again. */
  version: number;
  /** What the user says of its lines. Without it, nothing can be said. */
  remarks?: Remarks;
}

/** What the user says of the lines, until it is sent. */
export interface Remarks {
  all: Remark[];
  set: (all: Remark[]) => void;
}

/** The line a remark is on. */
const isOn = (remark: Pick<Remark, "line" | "gone">, { before, after, kind }: DiffRow): boolean =>
  remark.gone === (kind === "gone") && remark.line === (after ?? before);

/** What changed in a file: all of it, or only what is new. */
export function Diff({ id, path, version, remarks }: DiffProps) {
  const [opened, setOpened] = useState<OpenedFile | null>(null);
  const [since, setSince] = useState<string>();
  const [saying, setSaying] = useState<Omit<Remark, "text"> | null>(null);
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
  /** What stands under a line: what was said of it, or where to say it. */
  const under = (row: DiffRow): ReactNode => {
    if (!remarks) return null;
    const said = remarks.all.find((remark) => remark.path === path && isOn(remark, row));
    const others = remarks.all.filter((remark) => remark !== said);
    if (saying && isOn(saying, row)) {
      const keep = (text: string): void => {
        remarks.set([...others, { ...saying, text }]);
        setSaying(null);
      };
      return <RemarkField initial={said?.text ?? ""} onKeep={keep} onClose={() => setSaying(null)} />;
    }
    return (
      said && (
        <div className="remark">
          <p>{said.text}</p>
          <Button kind="icon" title="Edit" onPress={() => setSaying(said)}>
            <Icon name="edit" />
          </Button>
          <Button kind="icon" title="Remove" onPress={() => remarks.set(others)}>
            <Icon name="close" />
          </Button>
        </div>
      )
    );
  };
  const say = ({ before, after, kind, text: code }: DiffRow): void => setSaying({ path, line: after ?? before ?? 0, gone: kind === "gone", code });
  return (
    opened && (
      <>
        {opened.since.length > 0 && (
          <div className="diff-since">
            <Choice label="Changes shown" picks={opened.since} onPick={async (value) => setSince(value)} />
          </div>
        )}
        {opened.diff !== "" && <DiffLines text={opened.diff} path={path} onLine={remarks && say} under={under} />}
      </>
    )
  );
}

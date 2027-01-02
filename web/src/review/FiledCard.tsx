import { useContext, useEffect, useState } from "react";
import { getFiled } from "../api/client";
import type { Filed } from "../api/types";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { RunContext } from "../ui/CodeBlock";
import { DiffLines } from "../ui/DiffLines";
import { Icon } from "../ui/Icon";
import { reason } from "../ui/text";
import { FileTree } from "./FileTree";
import "./FiledCard.css";

/** Props for {@link FiledCard}. */
export interface FiledCardProps {
  /** The conversation the files come from. */
  id: string;
  filed: Filed;
  /** Puts the folder back as it was before them. */
  onUndo: () => Promise<unknown>;
}

/** Files that went in the folder: what changed in them, to read again, and the way back. */
export function FiledCard({ id, filed, onUndo }: FiledCardProps) {
  const run = useContext(RunContext);
  const sends = filed.push !== "" && run !== null;
  return (
    <Card
      icon={filed.place === "" ? "folder" : "commit"}
      title={filed.title}
      aside={
        <>
          {filed.place !== "" && <span className="filed__place">{filed.place}</span>}
          <span className={filed.undone ? "filed__state" : "filed__state filed__state--in"}>{filed.undone ? "Taken back" : "In your folder"}</span>
        </>
      }
      footer={
        !filed.can_undo && !sends ? undefined : (
          <>
            {sends && (
              <Button kind="plain" title={filed.push} onPress={() => run(filed.push)}>
                <Icon name="send" />
                Push
              </Button>
            )}
            {filed.can_undo && (
              <Button kind="danger" title="Put my files back as they were" arm onPress={onUndo}>
                <Icon name="undo" />
                Take back
              </Button>
            )}
          </>
        )
      }
    >
      <FileTree nodes={filed.tree} renderFile={(path) => <FiledDiff id={id} path={path} filed={filed.id} />} />
    </Card>
  );
}

/** What changed in one of them. */
function FiledDiff({ id, path, filed }: { id: string; path: string; filed: string }) {
  const [diff, setDiff] = useState("");
  useEffect(() => {
    getFiled(id, path, filed).then(setDiff, (error: unknown) => setDiff(reason(error)));
  }, [id, path, filed]);
  return diff !== "" && <DiffLines text={diff} path={path} />;
}

import { useState } from "react";
import type { Decision } from "../api/client";
import type { Accepted, Approval } from "../api/types";
import { Button } from "../ui/Button";
import { Card, CardPart } from "../ui/Card";
import { Icon } from "../ui/Icon";
import { Diff } from "./Diff";
import { FileTree } from "./FileTree";
import { leaves } from "./selection";
import type { Selection } from "./selection";
import "./ApprovalCard.css";

/** Props for {@link ApprovalCard}. */
export interface ApprovalCardProps {
  /** The conversation the files belong to. */
  id: string;
  approval: Approval;
  /** Changes with the files: their differences are read again. */
  version: number;
  onAccept: (decision: Decision) => Promise<Accepted | undefined>;
  /** Asks to drop every change. */
  onDiscard: () => void;
  /** Has the commit message written. */
  onPropose: () => Promise<unknown>;
  onAutoCommit: (on: boolean) => Promise<unknown>;
}

/** The files that wait: read them, choose them, then commit them or only put them in place. */
export function ApprovalCard(props: ApprovalCardProps) {
  const { id, approval, version, onAccept, onDiscard, onPropose, onAutoCommit } = props;
  const { place, tree, count, open, later, unproved, analysis } = approval;
  const [out, setOut] = useState<Selection>(new Set());
  const [draft, setDraft] = useState<string | null>(null);
  const [said, setSaid] = useState("");

  const paths = tree.flatMap(leaves).filter((path) => !out.has(path));
  const message = draft ?? approval.message;
  const branch = place.git !== null && place.git.refusal === "" ? place.git.branch : null;

  const accept = async (commit: boolean): Promise<void> => {
    const done = await onAccept(commit && branch !== null ? { paths, commit: { message, branch } } : { paths });
    if (done === undefined) return;
    setSaid(done.said);
    setDraft(null);
  };
  const anyway = unproved ? " anyway" : "";
  const name = branch === null ? "Changes to accept" : "Commit proposal";
  const none = !open || paths.length === 0;

  return (
    <Card
      icon="commit"
      title={later ? "Changes so far" : name}
      calls={open && !unproved}
      aside={
        <span className="approval__place" title={place.folder}>
          <span className="approval__folder">
            <bdi>{place.folder}</bdi>
          </span>
          {branch !== null && <span className="approval__branch">{branch}</span>}
        </span>
      }
      footer={
        later && branch === null ? undefined : <>
          {!later && branch !== null && (
            <Button
              kind={unproved ? "plain" : "primary"}
              hot="c"
              arm
              disabled={none || message.trim() === ""}
              onPress={() => accept(true)}
            >
              <Icon name="commit" />
              Confirm & commit{anyway}
            </Button>
          )}
          {!later && (
            <Button kind={branch === null && !unproved ? "primary" : "plain"} hot="a" arm disabled={none} onPress={() => accept(false)}>
              <Icon name="check" />
              {branch === null ? `Accept${anyway}` : "Accept without commit"}
            </Button>
          )}
          {!later && (
            <Button kind="danger" hot="d" disabled={!open} onPress={onDiscard}>
              <Icon name="drop" />
              Discard
            </Button>
          )}
          {branch !== null && (
            <label className="approval__auto" title="A proved work is accepted and committed without asking">
              <input
                type="checkbox"
                checked={approval.auto_commit}
                onChange={(event) => void onAutoCommit(event.target.checked)}
              />
              Auto-approve commits
            </label>
          )}
        </>
      }
    >
      {said !== "" && <p role="status">{said}</p>}
      {analysis !== "" && (
        <CardPart title="Analysis">
          <p className="approval__analysis">{analysis}</p>
        </CardPart>
      )}
      <CardPart title={later || branch === null ? "Files" : "Files to stage"} note={later ? undefined : `${paths.length} selected of ${count}`}>
        <FileTree
          nodes={tree}
          out={out}
          onChange={setOut}
          disabled={!open}
          renderFile={(path) => <Diff id={id} path={path} version={version} />}
        />
      </CardPart>
      {!later && branch !== null && (
        <CardPart
          title="Commit message"
          action={
            <Button kind="quiet" disabled={!open} onPress={() => onPropose().then(() => setDraft(null))}>
              {approval.message === "" ? "Write it for me" : "Write it again"}
            </Button>
          }
        >
          <textarea
            className="approval__message"
            aria-label="Commit message"
            rows={Math.min(14, Math.max(4, message.split("\n").length + 1))}
            spellCheck={false}
            placeholder="What these files change, and why"
            value={message}
            onChange={(event) => setDraft(event.target.value)}
          />
        </CardPart>
      )}
      {place.git !== null && place.git.refusal !== "" && (
        <p className="approval__refusal">No commit now: {place.git.refusal}</p>
      )}
    </Card>
  );
}

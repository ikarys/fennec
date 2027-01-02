import type { Decision } from "../api/client";
import type { Accepted, Approval, Remark } from "../api/types";
import { Button } from "../ui/Button";
import { Card, CardPart } from "../ui/Card";
import { Icon } from "../ui/Icon";
import { Markdown } from "../ui/Markdown";
import { plural } from "../ui/text";
import { AlwaysButton } from "./AlwaysButton";
import { Behind } from "./Behind";
import { Diff } from "./Diff";
import { FileTree } from "./FileTree";
import { Loss } from "./Loss";
import { selected } from "./selection";
import type { Draft } from "./useDraft";
import "./ApprovalCard.css";

/** Props for {@link ApprovalCard}. */
export interface ApprovalCardProps {
  /** The conversation the files belong to. */
  id: string;
  approval: Approval;
  draft: Draft;
  /** Changes with the files: their differences are read again. */
  version: number;
  onAccept: (decision: Decision) => Promise<Accepted | undefined>;
  /** Puts them there, and the next ones of this session without asking. Without it, that is not possible. */
  onAlways?: () => Promise<unknown>;
  /** Asks to drop every change. */
  onDiscard: () => void;
  /** Brings in what the user changed in their folder. */
  onRefresh: () => Promise<unknown>;
  /** Has the commit message written. */
  onPropose: () => Promise<unknown>;
  onAutoCommit: (on: boolean) => Promise<unknown>;
  /** Sends what the user says of the lines. Without it, nobody is there to read it. */
  onRemarks?: (remarks: Remark[]) => Promise<boolean>;
  /** Goes to the files, when they are shown elsewhere. Without it, they are here. */
  onFiles?: () => void;
}

/** The files that wait: read them, choose them, then commit them or only put them in place. */
export function ApprovalCard(props: ApprovalCardProps) {
  const { id, approval, version, draft, onAccept, onAlways, onDiscard, onRefresh, onPropose, onAutoCommit, onRemarks, onFiles } = props;
  const { place, tree, count, open, later, behind, loss, unproved, analysis } = approval;
  const { out, setOut, done, setDone, setMessage, remarks, setRemarks } = draft;

  const paths = selected(tree, out);
  const message = draft.message ?? approval.message;
  const branch = place.git !== null && place.git.refusal === "" ? place.git.branch : null;

  const accept = async (commit: boolean): Promise<void> => {
    const came = await onAccept(commit && branch !== null ? { paths, commit: { message, branch } } : { paths });
    if (came === undefined) return;
    setDone(came);
    // After a refusal the same message is tried again.
    setMessage(came.commit_error === "" ? null : message);
  };
  const anyway = unproved ? " anyway" : "";
  const name = branch === null ? "Files for your folder" : "Commit proposal";
  const refused = done !== null && done.commit_error !== "";
  const none = !open || paths.length === 0;
  // What holds from now on stands apart from what is done once.
  const always = !later && onAlways !== undefined;
  const commits = branch !== null && approval.auto_commit !== null;
  const speaks = onRemarks !== undefined && remarks.length > 0;
  // What the user has to say comes before what they take.
  const main = unproved || speaks ? "plain" : "primary";

  return (
    <Card
      icon={branch === null ? "folder" : "commit"}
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
        later && branch === null && !speaks ? undefined : <>
          {speaks && (
            <Button
              kind="primary"
              onPress={async () => {
                if (await onRemarks(remarks)) setRemarks([]);
              }}
            >
              <Icon name="send" />
              Send {plural(remarks.length, "comment")}
            </Button>
          )}
          {!later && branch !== null && (
            <Button
              kind={main}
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
            <Button kind={branch === null ? main : "plain"} hot="a" arm disabled={none} onPress={() => accept(false)}>
              <Icon name="check" />
              Put in my folder{anyway}
            </Button>
          )}
          {!later && (
            <Button kind="danger" hot="d" disabled={!open} onPress={onDiscard}>
              <Icon name="drop" />
              Discard
            </Button>
          )}
          {(always || commits) && (
            <span className="approval__lasting" role="group" aria-label="From now on">
              {always && <AlwaysButton onPress={onAlways} />}
              {commits && (
                <label className="approval__auto" title="A proved work is accepted and committed without asking">
                  <input
                    type="checkbox"
                    checked={approval.auto_commit ?? false}
                    onChange={(event) => void onAutoCommit(event.target.checked)}
                  />
                  Auto-approve commits
                </label>
              )}
            </span>
          )}
        </>
      }
    >
      {done !== null && (
        <p role={refused ? "alert" : "status"} className={refused ? "approval__refused" : undefined}>
          {done.said}
        </p>
      )}
      {behind !== "" && <Behind said={behind} disabled={!open} onRefresh={onRefresh} />}
      {loss !== "" && !later && <Loss said={loss} />}
      {analysis !== "" && (
        <CardPart title="Analysis">
          <p className="approval__analysis">
            <Markdown text={analysis} inline />
          </p>
        </CardPart>
      )}
      <CardPart
        title={later || branch === null ? "Files" : "Files to stage"}
        note={later ? undefined : `${paths.length} selected of ${count}`}
        action={
          onFiles && (
            <Button kind="quiet" onPress={onFiles}>
              <Icon name="files" />
              See what changed
            </Button>
          )
        }
      >
        {onFiles === undefined && (
          <FileTree
            nodes={tree}
            choice={{ out, onChange: setOut, disabled: !open }}
            renderFile={(path) => <Diff id={id} path={path} version={version} remarks={onRemarks && { all: remarks, set: setRemarks }} />}
          />
        )}
      </CardPart>
      {!later && branch !== null && (
        <CardPart
          title="Commit message"
          action={
            <Button kind="quiet" disabled={!open} onPress={() => onPropose().then(() => setMessage(null))}>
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
            onChange={(event) => setMessage(event.target.value)}
          />
        </CardPart>
      )}
      {place.git !== null && place.git.refusal !== "" && (
        <p className="approval__refusal">No commit now: {place.git.refusal}</p>
      )}
    </Card>
  );
}

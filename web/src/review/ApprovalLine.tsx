import type { Decision } from "../api/client";
import type { Approval } from "../api/types";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { plural } from "../ui/text";
import { AlwaysButton } from "./AlwaysButton";
import { Behind } from "./Behind";
import { Loss } from "./Loss";
import { selected } from "./selection";
import type { Selection } from "./selection";
import "./ApprovalLine.css";

/** Props for {@link ApprovalLine}. */
export interface ApprovalLineProps {
  approval: Approval;
  /** Files left out, on the card. */
  out: Selection;
  onAccept: (decision: Decision) => Promise<unknown>;
  /** Puts them there, and the next ones of this session without asking. Without it, that is not possible. */
  onAlways?: () => Promise<unknown>;
  /** Asks to drop every change. */
  onDiscard: () => void;
  /** Brings in what the user changed in their folder. */
  onRefresh: () => Promise<unknown>;
  /** Goes to the files, and to the commit. */
  onSee: () => void;
}

/** The files that wait, in one line: a talk goes on around it. */
export function ApprovalLine({ approval: { place, tree, count, behind, loss, unproved }, out, onAccept, onAlways, onDiscard, onRefresh, onSee }: ApprovalLineProps) {
  const paths = selected(tree, out);
  const commits = place.git !== null && place.git.refusal === "";
  return (
    <div className="waits" role="region" aria-label="Files that wait">
      <Icon name={commits ? "commit" : "folder"} />
      <p title={`For ${place.folder}`}>
        <b>{paths.length === count ? plural(count, "changed file") : `${paths.length} of ${plural(count, "changed file")}`}</b> for{" "}
        <span className="waits__place">
          <bdi>{place.folder}</bdi>
        </span>
      </p>
      {loss !== "" && <Loss said={loss} />}
      {behind !== "" && <Behind said={behind} disabled={false} onRefresh={onRefresh} />}
      <Button kind="quiet" onPress={onSee}>
        <Icon name="files" />
        {commits ? "Review & commit" : "See"}
      </Button>
      <Button kind={unproved ? "plain" : "primary"} hot="a" arm disabled={paths.length === 0} onPress={() => onAccept({ paths })}>
        <Icon name="check" />
        Put in my folder{unproved ? " anyway" : ""}
      </Button>
      <Button kind="danger" hot="d" onPress={onDiscard}>
        <Icon name="drop" />
        Discard
      </Button>
      {onAlways !== undefined && (
        <span className="waits__lasting">
          <AlwaysButton bare onPress={onAlways} />
        </span>
      )}
    </div>
  );
}

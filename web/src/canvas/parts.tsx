import { BaseEdge, EdgeLabelRenderer, Handle, Position, getBezierPath, useConnection } from "@xyflow/react";
import type { EdgeProps, NodeProps } from "@xyflow/react";
import { Portrait } from "../factory/Portrait";
import { Icon } from "../ui/Icon";
import { END, REFUSAL, START } from "./draw";
import type { LinkEdge, LoopNode, StepNode } from "./draw";

/** A step: who, and what they do. The dot on the right hands the work on, the red one sends it back. */
function StepBox({ id, data: { step, edits, up, refuses } }: NodeProps<StepNode>) {
  const linking = useConnection((one) => one.inProgress && one.fromNode.id !== id);
  const { face, mark, loose, count } = step;
  return (
    <div className={`step${face ? "" : " step--edge"}${mark ? ` step--${mark}` : ""}${loose ? " step--loose" : ""}`}>
      {id !== START && <Handle type="target" position={Position.Left} isConnectableStart={false} className={linking ? "is-wide" : ""} />}
      {face === null ? (
        <>
          <Icon name={id === START ? "edit" : "hand"} />
          <b>{id === START ? "Your request" : "You decide"}</b>
        </>
      ) : (
        <>
          <header>
            <Portrait face={face} size="middle" />
            <span>
              <b>{face.name}</b>
              <i>{face.role}</i>
            </span>
            {count !== "" && <span className="step__count">{count}</span>}
            {mark === "done" && count === "" && <Icon name="done" label="Done" />}
            {mark === "now" && <Icon name="work" label="Working" spins />}
            {mark === "needs" && <Icon name="hand" label="Waits for you" />}
            {mark === "bad" && <Icon name="alert" label="Went wrong" />}
          </header>
          <p>
            {loose !== "" && <Icon name="alert" />}
            {loose || step.does}
          </p>
        </>
      )}
      {id !== END && <Handle type="source" position={Position.Right} title={edits ? "Drag to who comes next" : undefined} />}
      {face !== null && (
        <Handle
          type="source"
          id={REFUSAL}
          className={refuses ? "" : "is-spare"}
          position={up ? Position.Top : Position.Bottom}
          title={edits ? "Drag to who gets it back when it is refused" : undefined}
        />
      )}
    </div>
  );
}

/** What is done once for each part. */
function LoopBox({ data: { part } }: NodeProps<LoopNode>) {
  return (
    <div className="loop">
      <span>
        <Icon name="groups" />
        For each {part}
      </span>
    </div>
  );
}

/** A link that hands the work on. */
function OnwardLink({ markerEnd, ...at }: EdgeProps<LinkEdge>) {
  return <BaseEdge path={getBezierPath({ ...at, curvature: 0.3 })[0]} markerEnd={markerEnd} interactionWidth={24} />;
}

/** A link that sends back what is refused. */
function BackLink({ markerEnd, data }: EdgeProps<LinkEdge>) {
  if (data === undefined) return null;
  const { path, spot, taken } = data;
  return (
    <>
      <BaseEdge path={path} markerEnd={markerEnd} interactionWidth={16} />
      <EdgeLabelRenderer>
        <span
          className={taken > 0 ? "refusal refusal--taken" : "refusal"}
          style={{ transform: `translate(-50%, -50%) translate(${spot[0]}px, ${spot[1]}px)` }}
        >
          {taken > 0 ? `Sent back ${taken}×` : "If refused"}
        </span>
      </EdgeLabelRenderer>
    </>
  );
}

/** How the canvas draws each thing. Kept out of the components: a new object would draw everything again. */
export const DRAWN = { nodeTypes: { step: StepBox, loop: LoopBox }, edgeTypes: { onward: OnwardLink, back: BackLink } };

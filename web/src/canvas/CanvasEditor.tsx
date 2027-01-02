import { Background, Controls, ReactFlow, ReactFlowProvider, useReactFlow } from "@xyflow/react";
import type { OnConnectEnd } from "@xyflow/react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { DragEvent } from "react";
import type { FlowEdit, FlowSheet, Spot } from "../api/factory-types";
import { Button } from "../ui/Button";
import { Field } from "../ui/Field";
import { Icon } from "../ui/Icon";
import { CrewBar, CrewMenu } from "./Crew";
import { draw, FIT, linkId, REFUSAL } from "./draw";
import type { DrawnNode, LinkEdge, Places } from "./draw";
import { DRAWN } from "./parts";
import { PickedStrip } from "./PickedStrip";
import "./canvas.css";

/** Half a step: what is let go is held by its middle. */
const MIDDLE = { x: 77, y: 47 };
/** The room the menu takes. */
const MENU = { wide: 200, tall: 240 };

/** Props for {@link CanvasEditor}. */
export interface CanvasEditorProps {
  flow: FlowSheet;
  /** Why the last change was refused, "" when it was not. */
  error: string;
  /** Changes the workflow. Resolves to the id of the step it added, or to `undefined` when it was refused. */
  onEdit: (edit: FlowEdit) => Promise<string | undefined>;
}

/** A workflow to draw: who works, in which order, and who gets back what is refused. */
export function CanvasEditor(props: CanvasEditorProps) {
  return (
    <ReactFlowProvider>
      <Editor {...props} />
    </ReactFlowProvider>
  );
}

/** The canvas shows what the server holds. Here is only what the hand is doing. */
function Editor({ flow, error, onEdit }: CanvasEditorProps) {
  const { canvas, people } = flow;
  const view = useReactFlow<DrawnNode, LinkEdge>();
  const box = useRef<HTMLDivElement>(null);
  const [picked, setPicked] = useState("");
  const [places, setPlaces] = useState<Places>({});
  /** A link let go on nothing: who should be there? */
  const [ask, setAsk] = useState<{ spot: Spot; left: number; top: number } | null>(null);
  /** The link a teammate is held above. */
  const [over, setOver] = useState("");
  /** Grows when everything must be brought back into view. */
  const [turn, setTurn] = useState(0);
  const { nodes, edges } = useMemo(
    () => draw(canvas, { edits: true, picked: over || picked, places }),
    [canvas, over, picked, places],
  );
  useEffect(() => {
    const calm = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (turn > 0) void view.fitView({ ...FIT, duration: calm ? 0 : 200 });
  }, [turn, view]);

  const change = async (edit: FlowEdit, { fit = false } = {}): Promise<void> => {
    setAsk(null);
    const made = await onEdit(edit);
    if (made) setPicked(made);
    if (fit) setTurn((now) => now + 1);
  };
  const add = (who: string, spot: Spot) => change({ do: "add", who, spot }, { fit: spot.at !== "free" });
  /** Where a press adds someone: into the link or after the step that is selected, else at the end. */
  const next = (): Spot => {
    const link = canvas.links.find((one) => !one.back && linkId(one) === picked);
    if (link) return { at: "link", from: link.from, to: link.to };
    return canvas.steps.some((one) => one.id === picked) ? { at: "after", id: picked } : { at: "last" };
  };
  const remove = (): void => {
    const link = canvas.links.find((one) => linkId(one) === picked);
    if (link) void change({ do: "remove", steps: [], links: [{ from: link.from, to: link.to, back: link.back }] });
    else if (picked !== "") void change({ do: "remove", steps: [picked], links: [] });
  };
  /** Keeps what was moved. Until the server has it, it stays where the hand left it. */
  const keep = async (moved: Places): Promise<void> => {
    await onEdit({ do: "move", steps: Object.entries(moved).map(([id, { x, y }]) => ({ id, x: Math.round(x), y: Math.round(y) })) });
    setPlaces((now) => Object.fromEntries(Object.entries(now).filter(([id, place]) => place !== moved[id])));
  };
  const letGo: OnConnectEnd = (event, { toNode, fromNode, fromHandle, to }) => {
    if (toNode || !fromNode || !to || fromHandle?.id === REFUSAL || !box.current) return;
    const hand = "changedTouches" in event ? event.changedTouches[0] : event;
    if (!hand) return;
    const around = box.current.getBoundingClientRect();
    setAsk({
      spot: { at: "beside", from: fromNode.id, x: Math.round(to.x - MIDDLE.x), y: Math.round(to.y - MIDDLE.y) },
      left: Math.max(0, Math.min(hand.clientX - around.left, around.width - MENU.wide)),
      top: Math.max(0, Math.min(hand.clientY - around.top, around.height - MENU.tall)),
    });
  };
  /** The way forward under a teammate that is held. */
  const under = ({ target }: DragEvent): string => {
    const id = (target as Element).closest(".react-flow__edge")?.getAttribute("data-id") ?? "";
    return canvas.links.some((one) => !one.back && linkId(one) === id) ? id : "";
  };
  const drop = (event: DragEvent): void => {
    event.preventDefault();
    setOver("");
    const who = event.dataTransfer.getData("text/plain");
    if (!people.some((one) => one.id === who)) return;
    const link = canvas.links.find((one) => linkId(one) === under(event));
    const at = view.screenToFlowPosition({ x: event.clientX, y: event.clientY });
    void add(
      who,
      link
        ? { at: "link", from: link.from, to: link.to }
        : { at: "free", x: Math.round(at.x - MIDDLE.x), y: Math.round(at.y - MIDDLE.y) },
    );
  };
  /** The selection follows the library: what it lets go of is let go of only if nothing else was taken. */
  const pick = (id: string, on: boolean): void => setPicked((now) => (on ? id : now === id ? "" : now));

  return (
    <section className="flow" aria-label="Workflow">
      <div className="canvas__frame">
        <span>Each part of the work is a</span>
        <Field label="What one part is" value={flow.part} placeholder="chapter, picture, task…" onSave={(part) => onEdit({ do: "frame", part, settle: flow.settle })} />
        <span>Ask me first about</span>
        <Field label="What to settle before the plan" value={flow.settle} placeholder="what you want to choose before the plan: the style, the length…" onSave={(settle) => onEdit({ do: "frame", part: flow.part, settle })} />
      </div>
      <div className="canvas__bar">
        <span>Add</span>
        <CrewBar people={people} onPick={(who) => void add(who, next())} />
        <Button kind="plain" title="Line everything up" onPress={() => change({ do: "tidy" }, { fit: true })}>
          <Icon name="workflow" />
          Tidy up
        </Button>
      </div>
      <div className="canvas canvas--edits" ref={box} onKeyDown={(event) => event.key === "Escape" && setAsk(null)}>
        <ReactFlow<DrawnNode, LinkEdge>
          nodes={nodes}
          edges={edges}
          {...DRAWN}
          fitView
          fitViewOptions={FIT}
          minZoom={0.3}
          maxZoom={1.6}
          connectionRadius={12}
          deleteKeyCode={["Delete", "Backspace"]}
          selectionKeyCode={null}
          multiSelectionKeyCode={null}
          elevateNodesOnSelect={false}
          onNodesChange={(changes) => {
            const moved: Places = {};
            for (const { id } of canvas.steps) {
              for (const one of changes.getForNode(id)) {
                if (one.type === "select") pick(id, one.selected);
                if (one.type !== "position" || !one.position) continue;
                moved[id] = one.position;
                if (!one.dragging) void keep({ [id]: one.position });
              }
            }
            if (Object.keys(moved).length > 0) setPlaces((now) => ({ ...now, ...moved }));
          }}
          onEdgesChange={(changes) => {
            for (const { id } of edges) for (const one of changes.getForEdge(id)) if (one.type === "select") pick(id, one.selected);
          }}
          isValidConnection={({ source, target, sourceHandle }) => {
            const from = canvas.steps.find((one) => one.id === source);
            return (sourceHandle === REFUSAL ? from?.back : from?.onward)?.includes(target) ?? false;
          }}
          onConnect={({ source: from, target: to, sourceHandle }) =>
            void change({ do: sourceHandle === REFUSAL ? "refuse" : "link", from, to })
          }
          onConnectEnd={letGo}
          onBeforeDelete={async () => {
            // The server removes, and says what is left.
            remove();
            return false;
          }}
          onPaneClick={() => setAsk(null)}
          onMoveStart={(event) => event && setAsk(null)}
          onDragOver={(event) => {
            event.preventDefault();
            setOver(under(event));
          }}
          onDragLeave={({ currentTarget, relatedTarget }) => {
            // Going from one thing of the canvas to another is not leaving it.
            if (!currentTarget.contains(relatedTarget as Element | null)) setOver("");
          }}
          onDrop={drop}
        >
          <Background gap={20} size={1.2} color="var(--line)" />
          <Controls showInteractive={false} fitViewOptions={FIT} />
        </ReactFlow>
        {ask && <CrewMenu people={people} left={ask.left} top={ask.top} onPick={(who) => void add(who, ask.spot)} />}
      </div>
      {error !== "" && (
        <p className="canvas__error" role="alert">
          <Icon name="warning" />
          {error}
        </p>
      )}
      <PickedStrip flow={flow} picked={picked} onEdit={change} />
    </section>
  );
}

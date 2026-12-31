import { MarkerType, Position } from "@xyflow/react";
import type { Edge, FitViewOptions, Node } from "@xyflow/react";
import type { Canvas, Link, Step } from "../api/factory-types";

/** The two ends of a workflow. */
export const [START, END] = ["start", "end"];
/** The dot a refusal leaves from. */
export const REFUSAL = "refusal";
/** Width of a dot. */
const DOT = 11;

/** How a canvas is brought into view: never bigger than drawn, never too small to read. */
export const FIT: FitViewOptions = { padding: { top: "28px", bottom: "56px", x: "16px" }, maxZoom: 1, minZoom: 0.6 };

/** A step as the canvas holds it. */
export type StepNode = Node<{ step: Step; edits: boolean; up: boolean; refuses: boolean }, "step">;
/** A frame around what is done for each part, behind the steps. */
export type LoopNode = Node<{ part: string }, "loop">;
/** What the canvas holds. */
export type DrawnNode = StepNode | LoopNode;
/** A link as the canvas holds it. */
export type LinkEdge = Edge<{ taken: number; path: string; spot: [number, number] }, "onward" | "back">;

/** Where the steps are while they are being moved, by their id. */
export type Places = Record<string, { x: number; y: number }>;

/** The name of a link, unique in its workflow. */
export const linkId = ({ from, to, back }: Link): string => `${from}${back ? "<" : ">"}${to}`;

/** The frame of the steps done for each part, none when there are none. */
function loop(steps: Step[], part: string): LoopNode[] {
  const each = steps.filter((step) => step.each);
  if (each.length === 0) return [];
  // Room for its name above, and for what goes back under.
  const x = Math.min(...each.map((step) => step.x)) - 11;
  const y = Math.min(...each.map((step) => step.y)) - 14;
  const width = Math.max(...each.map((step) => step.x + step.wide)) + 11 - x;
  const height = Math.max(...each.map((step) => step.y + step.tall)) + 34 - y;
  const still = { selectable: false, draggable: false, connectable: false, deletable: false, focusable: false };
  const place = { position: { x, y }, width, height, measured: { width, height }, zIndex: -1 };
  // The hand goes through it, to the canvas.
  return [{ id: "loop", type: "loop", ...place, ...still, style: { pointerEvents: "none" }, data: { part } }];
}

/** Draws a workflow. `picked` is the step or the link that is selected. */
export function draw(
  canvas: Canvas,
  { edits = false, picked = "", places = {} }: { edits?: boolean; picked?: string; places?: Places } = {},
): { nodes: DrawnNode[]; edges: LinkEdge[] } {
  const steps = new Map(canvas.steps.map((step) => [step.id, { ...step, ...places[step.id] }]));
  // A refusal goes around by the top when who gets it is lower on the canvas.
  const around = canvas.links.flatMap((link) => {
    const [from, to] = [steps.get(link.from), steps.get(link.to)];
    if (!link.back || from === undefined || to === undefined) return [];
    return [{ link, from, to, up: from.y < to.y - 4, left: Math.min(from.x, to.x), right: Math.max(from.x, to.x) }];
  });
  type Around = (typeof around)[number];
  // The longest way around goes the furthest: two refusals never share a line.
  const within = (one: Around) => (it: Around) =>
    it.up === one.up && it.right - it.left < one.right - one.left && it.left < one.right && one.left < it.right;

  const nodes = [...steps.values()].map((step): StepNode => {
    const refusal = around.find((one) => one.link.from === step.id);
    const up = refusal?.up ?? false;
    const dot = (x: number, y: number) => ({ x: x - DOT / 2, y: y - DOT / 2, width: DOT, height: DOT });
    return {
      id: step.id,
      type: "step",
      position: { x: step.x, y: step.y },
      width: step.wide,
      height: step.tall,
      // Its size and its dots are known: nothing has to be measured in the page.
      measured: { width: step.wide, height: step.tall },
      handles: [
        ...(step.id === START ? [] : [{ type: "target" as const, position: Position.Left, ...dot(0, step.tall / 2) }]),
        ...(step.id === END ? [] : [{ type: "source" as const, position: Position.Right, ...dot(step.wide, step.tall / 2) }]),
        ...(step.face === null
          ? []
          : [
              {
                type: "source" as const,
                id: REFUSAL,
                position: up ? Position.Top : Position.Bottom,
                ...dot(step.wide / 2, up ? 0 : step.tall),
              },
            ]),
      ],
      selected: picked === step.id,
      deletable: step.face !== null,
      ariaLabel: step.face ? `${step.face.name}: ${step.loose || step.does}` : step.id === START ? "Your request" : "You decide",
      data: { step, edits, up, refuses: refusal !== undefined },
    };
  });

  const edges = canvas.links.map((link): LinkEdge => {
    const id = linkId(link);
    const bent = around.find((one) => one.link === link);
    const color = link.back ? "var(--bad)" : "var(--faint)";
    return {
      id,
      source: link.from,
      target: link.to,
      sourceHandle: link.back ? REFUSAL : null,
      type: link.back ? "back" : "onward",
      className: link.back ? "is-back" : link.taken > 0 ? "is-done" : "",
      selected: picked === id,
      markerEnd: { type: MarkerType.ArrowClosed, color, width: 20, height: 20, markerUnits: "userSpaceOnUse" },
      data: { taken: link.taken, ...(bent ? goAround(bent, 20 + 17 * around.filter(within(bent)).length) : { path: "", spot: [0, 0] }) },
    };
  });
  return { nodes: [...loop([...steps.values()], canvas.part), ...nodes], edges };
}

/** The way of a refusal: around the steps, `depth` below or above them, so that it never crosses the way forward. */
function goAround({ from, to, up }: { from: Step; to: Step; up: boolean }, depth: number): { path: string; spot: [number, number] } {
  const side = up ? -1 : 1;
  const [x1, x2] = [from.x + from.wide / 2, to.x + to.wide / 2 - 24];
  const [y1, y2] = [from.y + (up ? 0 : from.tall), to.y + (up ? 0 : to.tall)];
  const y = (up ? Math.min(y1, y2) : Math.max(y1, y2)) + side * depth;
  const way = Math.sign(x2 - x1) || -1;
  const near = y - side * 6;
  return {
    path: `M${x1},${y1} V${near} Q${x1},${y} ${x1 + way * 6},${y} H${x2 - way * 6} Q${x2},${y} ${x2},${near} V${y2 + side * 2}`,
    spot: [x1 + way * 44, y],
  };
}

import { ReactFlow } from "@xyflow/react";
import type { Canvas } from "../api/factory-types";
import { draw, FIT } from "./draw";
import { DRAWN } from "./parts";
import "./canvas.css";

/** Where a work is on its workflow: done, under way, ahead, and what was sent back. Nothing changes there. */
export function LiveCanvas({ canvas }: { canvas: Canvas }) {
  const tops = canvas.steps.map((step) => step.y);
  const tall = Math.max(...canvas.steps.map((step) => step.y + step.tall)) - Math.min(...tops);
  return (
    <div className="canvas canvas--live" style={{ height: Math.min(460, tall + 104) }}>
      <ReactFlow
        {...draw(canvas)}
        {...DRAWN}
        fitView
        fitViewOptions={FIT}
        minZoom={0.3}
        forceColorMode="dark"
        nodesDraggable={false}
        nodesConnectable={false}
        elementsSelectable={false}
        nodesFocusable={false}
        edgesFocusable={false}
        zoomOnScroll={false}
        preventScrolling={false}
      />
    </div>
  );
}

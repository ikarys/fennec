import { Controls, ReactFlow, useReactFlow, useViewport, useViewportStore } from "@xyflow/react";
import type { FitViewOptions, Node, NodeProps } from "@xyflow/react";
import { useEffect } from "react";
import type { CSSProperties } from "react";
import type { Mockup, Screen } from "../api/types";
import { SANDBOX } from "./sandbox";
import "../canvas/canvas.css";
import "./BoardView.css";

/** Props for {@link BoardView}. */
export interface BoardViewProps {
  board: Mockup;
  /** Path of the only screen to show, to use it. `null` for all of them, side by side. */
  open: string | null;
  /** Changes when the user wants everything loaded again. */
  asked: number;
  onOpen: (path: string) => void;
}

type ScreenNode = Node<{ screen: Screen; alone: boolean; asked: number; onOpen: (path: string) => void }, "screen">;
type RowNode = Node<{ name: string }, "row">;

/** How it is brought into view: whole, and never bigger than it is. */
const FIT: FitViewOptions = { padding: { top: "32px", bottom: "16px", x: "16px" }, maxZoom: 1, minZoom: 0.02 };
const STILL = { draggable: false, selectable: false, connectable: false, deletable: false, focusable: false };
const KINDS = { screen: ScreenFrame, row: RowName };

/** What is written on the board keeps its size, however far the board is: `--px` is one pixel of the page. */
function useInk(): CSSProperties {
  const { zoom } = useViewport();
  return { "--px": `calc(${1 / zoom}px * var(--zoom, 1))` } as CSSProperties;
}

/** One screen. Among the others it is only seen: a click opens it. Alone it is used. */
function ScreenFrame({ data: { screen, alone, asked, onOpen } }: NodeProps<ScreenNode>) {
  const ink = useInk();
  return (
    <div className={alone ? "screen screen--alone" : "screen"} style={ink}>
      {!alone && <span className="screen__name">{screen.name}</span>}
      <iframe
        key={`${screen.at} ${asked}`}
        title={screen.name}
        src={screen.url}
        loading="lazy"
        tabIndex={alone ? undefined : -1}
        sandbox={alone ? SANDBOX.used : SANDBOX.seen}
      />
      {!alone && <button type="button" aria-label={`Open ${screen.name}`} onClick={() => onOpen(screen.path)} />}
    </div>
  );
}

/** The name of a row, above its screens. */
function RowName({ data: { name } }: NodeProps<RowNode>) {
  return (
    <b className="screen__row" style={useInk()}>
      {name}
    </b>
  );
}

/** Brings everything into view again when its room changes, or when there is another screen. */
function Fitted({ all }: { all: string }) {
  const { fitView } = useReactFlow();
  const wide = useViewportStore((pane) => pane.width);
  const tall = useViewportStore((pane) => pane.height);
  useEffect(() => void fitView(FIT), [fitView, wide, tall, all]);
  return null;
}

/** The screens of a mock-up at the place the server gives them, or one of them to try. */
export function BoardView({ board, open, asked, onOpen }: BoardViewProps) {
  const alone = open !== null;
  const shown = alone ? board.screens.filter((screen) => screen.path === open) : board.screens;
  const screens = shown.map((screen): ScreenNode => {
    const { path, x, y, wide: width, tall: height } = screen;
    const place = { position: { x, y }, width, height, measured: { width, height } };
    return { id: path, type: "screen", ...place, ...STILL, style: { pointerEvents: "all" }, data: { screen, alone, asked, onOpen } };
  });
  const size = { width: 1, height: 1 };
  const rows = (alone ? [] : board.rows).map(
    ({ name, y }): RowNode => ({ id: `row ${name}`, type: "row", position: { x: 0, y }, ...size, measured: size, ...STILL, data: { name } }),
  );
  return (
    <div className="canvas board">
      <ReactFlow
        key={open}
        nodes={[...rows, ...screens]}
        nodeTypes={KINDS}
        minZoom={0.02}
        maxZoom={2}
        panOnDrag={!alone}
        zoomOnScroll={!alone}
        zoomOnPinch={!alone}
        zoomOnDoubleClick={false}
        deleteKeyCode={null}
        panActivationKeyCode={null}
        selectionKeyCode={null}
      >
        <Fitted all={shown.map((screen) => screen.path).join("\n")} />
        {!alone && <Controls showInteractive={false} fitViewOptions={FIT} />}
      </ReactFlow>
    </div>
  );
}

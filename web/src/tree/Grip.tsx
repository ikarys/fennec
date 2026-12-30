import { useEffect, useState } from "react";
import type { KeyboardEvent, PointerEvent } from "react";
import { zoom } from "../ui/zoom";
import "./Grip.css";

/** Name under which the width is remembered. */
const WIDTH = "treeWidth";
/** Widths of the tree, in pixels. */
const [USUAL, LEAST, MOST] = [288, 200, 560];

const within = (width: number): number => Math.round(Math.min(MOST, Math.max(LEAST, width)));

/** The edge of the tree: drag it, or use the arrows. A double click goes back to the usual width. */
export function Grip() {
  const [width, setWidth] = useState(() => within(Number(localStorage.getItem(WIDTH)) || USUAL));
  useEffect(() => {
    localStorage.setItem(WIDTH, String(width));
    document.documentElement.style.setProperty("--tree", `${width}px`);
  }, [width]);
  const drag = ({ currentTarget: edge, pointerId, clientX }: PointerEvent<HTMLDivElement>): void => {
    if (!edge.hasPointerCapture(pointerId)) return;
    setWidth(within((clientX - (edge.parentElement?.getBoundingClientRect().left ?? 0)) / zoom()));
  };
  const press = (event: KeyboardEvent): void => {
    const step = { ArrowLeft: -16, ArrowRight: 16 }[event.key];
    if (step === undefined) return;
    event.preventDefault();
    setWidth(within(width + step));
  };
  return (
    <div
      className="grip"
      role="separator"
      aria-orientation="vertical"
      aria-label="Width of the tree"
      aria-valuemin={LEAST}
      aria-valuemax={MOST}
      aria-valuenow={width}
      tabIndex={0}
      title="Drag to resize, double-click to reset"
      onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
      onPointerMove={drag}
      onDoubleClick={() => setWidth(USUAL)}
      onKeyDown={press}
    />
  );
}

import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent, PointerEvent } from "react";

/** Name under which the width is remembered. */
const WIDTH = "viewWidth";
/** Share of the window, in percent, until the user drags it. */
const USUAL = 46;

/** The edge of the viewer: drag it, or use the arrows. A double click goes back to the usual width. */
export function Grip() {
  const [width, setWidth] = useState(() => Number(localStorage.getItem(WIDTH)) || USUAL);
  const [held, setHeld] = useState(false);
  const edge = useRef<HTMLDivElement>(null);
  useEffect(() => {
    localStorage.setItem(WIDTH, String(width));
    document.body.style.setProperty("--view", `${width}vw`);
  }, [width]);
  useEffect(() => {
    document.body.classList.toggle("resizing", held);
    return () => document.body.classList.remove("resizing");
  }, [held]);

  // The style keeps it within bounds: what is really shown is the start of the next step.
  const shown = (): number => ((edge.current?.parentElement?.offsetWidth ?? 0) / window.innerWidth) * 100 || width;
  const take = (event: PointerEvent<HTMLDivElement>): void => {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    setHeld(true);
  };
  const press = (event: KeyboardEvent): void => {
    const step = { ArrowLeft: 2, ArrowRight: -2 }[event.key];
    if (step === undefined) return;
    event.preventDefault();
    setWidth(shown() + step);
  };
  return (
    <div
      ref={edge}
      className="grip"
      role="separator"
      aria-orientation="vertical"
      aria-label="Width of the page"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(width)}
      tabIndex={0}
      title="Drag to resize, double-click to reset"
      onPointerDown={take}
      onPointerMove={(event) => held && setWidth((1 - event.clientX / window.innerWidth) * 100)}
      onLostPointerCapture={() => setHeld(false)}
      onDoubleClick={() => setWidth(USUAL)}
      onKeyDown={press}
    />
  );
}

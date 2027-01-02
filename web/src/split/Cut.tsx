import type { KeyboardEvent, PointerEvent } from "react";
import "../tree/Grip.css";

/** Share of the left side, in hundredths. */
const [EVEN, LEAST, MOST] = [50, 28, 72];

const within = (share: number): number => Math.round(Math.min(MOST, Math.max(LEAST, share)));

/** Name under which the share is remembered. */
const SHARE = "splitCut";

/** The share of the last time. */
export const rememberedCut = (): number => within(Number(localStorage.getItem(SHARE)) || EVEN);

/** The edge between two sides: drag it, or use the arrows. A double click makes them even. */
export function Cut({ share, onShare }: { share: number; onShare: (share: number) => void }) {
  const set = (to: number): void => {
    localStorage.setItem(SHARE, String(within(to)));
    onShare(within(to));
  };
  const drag = ({ currentTarget: edge, pointerId, clientX }: PointerEvent<HTMLDivElement>): void => {
    const room = edge.parentElement?.getBoundingClientRect();
    if (room === undefined || !edge.hasPointerCapture(pointerId)) return;
    set(((clientX - room.left) / room.width) * 100);
  };
  const press = (event: KeyboardEvent): void => {
    const step = { ArrowLeft: -2, ArrowRight: 2 }[event.key];
    if (step === undefined) return;
    event.preventDefault();
    set(share + step);
  };
  return (
    <div
      className="grip panes__cut"
      role="separator"
      aria-orientation="vertical"
      aria-label="Width of the left side"
      aria-valuemin={LEAST}
      aria-valuemax={MOST}
      aria-valuenow={share}
      tabIndex={0}
      title="Drag to resize, double-click for even sides"
      onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
      onPointerMove={drag}
      onDoubleClick={() => set(EVEN)}
      onKeyDown={press}
    />
  );
}

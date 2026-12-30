import type { Doings } from "../api/step-types";
import { useFollow } from "../ui/useFollow";
import { StepRows } from "./StepRows";
import "./LiveSteps.css";

/** What is being done now, in a view of its own that stays at its end: what stands around it does not move. */
export function LiveSteps({ doings }: { doings: Doings }) {
  const { view, onScroll, onClick } = useFollow<HTMLDivElement>(true);
  return (
    <div ref={view} className="steps__live" aria-busy="true" onScroll={onScroll} onClick={onClick}>
      <StepRows rows={doings.rows} live />
    </div>
  );
}

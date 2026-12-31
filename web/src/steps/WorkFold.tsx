import { useState } from "react";
import type { Work } from "../api/step-types";
import emblem from "../app/emblem.png";
import { Flair } from "../ui/Flair";
import { Icon } from "../ui/Icon";
import { Bits } from "./Bits";
import { StepRows } from "./StepRows";
import "./WorkFold.css";

/** Props for {@link WorkFold}. */
export interface WorkFoldProps {
  work: Work;
}

/** All that was done for an answer, in one line that opens. */
export function WorkFold({ work: { summary, rows } }: WorkFoldProps) {
  const [open, setOpen] = useState(false);
  return (
    <div className="sum">
      <button type="button" className="sum__line" aria-expanded={open} onClick={() => setOpen(!open)}>
        <Icon name="chevron" />
        <Flair hue="blue">
          <img className="who" src={emblem} alt="" />
        </Flair>
        <Bits bits={summary} />
      </button>
      {open && <StepRows rows={rows} />}
    </div>
  );
}

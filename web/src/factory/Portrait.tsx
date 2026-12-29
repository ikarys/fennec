import type { StepMark } from "../api/types";
import type { Face } from "../api/factory-types";
import { Icon } from "../ui/Icon";
import portraits from "./portraits.svg";
import "./Portrait.css";

/** Props for {@link Portrait}. */
export interface PortraitProps {
  face: Pick<Face, "face" | "hue">;
  size?: "small" | "middle" | "large";
  /** How far their part of a work is. */
  mark?: StepMark;
  /** What it says, when no text beside it does. */
  label?: string;
}

/** Who someone is, at a glance. The user has a hand, who left has nothing. */
export function Portrait({ face: { face, hue }, size = "small", mark, label }: PortraitProps) {
  return (
    <span
      className={`face face--${size}${mark ? ` face--${mark}` : ""}`}
      data-hue={face === "me" || face === "" ? undefined : hue}
      role={label ? "img" : undefined}
      aria-label={label}
      title={label}
    >
      {face === "me" && <Icon name="hand" />}
      {face !== "me" && face !== "" && (
        <svg aria-hidden="true">
          <use href={`${portraits}#${face}`} />
        </svg>
      )}
    </span>
  );
}

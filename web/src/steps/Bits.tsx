import type { Bit } from "../api/step-types";
import { FlairIcon } from "../ui/Flair";
import "./Bits.css";

/** Props for {@link Bits}. */
export interface BitsProps {
  bits: Bit[];
}

/** A few words side by side, each in the colour of what it means. */
export function Bits({ bits }: BitsProps) {
  return bits.map(({ text, tone }, at) => (
    <span key={at} className={`bit bit--${tone}`}>
      {tone === "steps" && <FlairIcon hue="violet" name="list" />}
      {tone === "files" && <FlairIcon hue="you" name="files" />}
      {text}
    </span>
  ));
}

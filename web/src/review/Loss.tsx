import { Icon } from "../ui/Icon";
import "./Loss.css";

/** Props for {@link Loss}. */
export interface LossProps {
  /** What would be lost, and what to do for it. */
  said: string;
}

/** Warns that files would go for good. */
export function Loss({ said }: LossProps) {
  return (
    <div className="loss" role="alert">
      <Icon name="warning" />
      <span>{said}</span>
    </div>
  );
}

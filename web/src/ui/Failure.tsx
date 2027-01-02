import type { ReactNode } from "react";
import { Fold } from "./Fold";
import { Icon } from "./Icon";
import "./Failure.css";

/** Props for {@link Failure}. */
export interface FailureProps {
  /** What went wrong, in a sentence. */
  said: string;
  /** What a program said of it, "" when the sentence holds it all. */
  detail: string;
  /** What can be done about it. */
  children?: ReactNode;
}

/** What went wrong, said the same way everywhere: a sentence, what is behind it on demand, and what to do. */
export function Failure({ said, detail, children }: FailureProps) {
  return (
    <div className="failure">
      <Icon name="alert" />
      <div className="failure__words">
        <p role="alert">{said}</p>
        {detail !== "" && (
          <Fold summary="Details">
            <pre>{detail}</pre>
          </Fold>
        )}
      </div>
      {children}
    </div>
  );
}

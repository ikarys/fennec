import { useContext, useEffect, useState } from "react";
import { getStep } from "../api/client";
import type { Detail } from "../api/step-types";
import { reason } from "../ui/text";
import { SessionContext } from "./session";
import { StepPane } from "./StepPane";

/** Props for {@link StepDetail}. */
export interface StepDetailProps {
  /** Its number in the conversation. */
  step: number;
}

/** What a step showed, read when it is opened. */
export function StepDetail({ step }: StepDetailProps) {
  const session = useContext(SessionContext);
  const [detail, setDetail] = useState<Detail | null>(null);
  useEffect(() => {
    let shown = true;
    const show = (read: Detail): void => {
      if (shown) setDetail(read);
    };
    getStep(session, step).then(show, (error: unknown) => show({ title: "", form: "thought", text: reason(error) }));
    return () => {
      shown = false;
    };
  }, [session, step]);
  return detail && <StepPane {...detail} />;
}

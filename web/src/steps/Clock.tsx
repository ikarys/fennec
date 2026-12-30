import { useEffect, useState } from "react";
import { spent } from "../ui/text";

/** Props for {@link Clock}. */
export interface ClockProps {
  /** In Unix seconds. */
  since: number;
}

/** How long something has been running, second after second. */
export function Clock({ since }: ClockProps) {
  const [, tick] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => tick((count) => count + 1), 1000);
    return () => clearInterval(timer);
  }, []);
  return spent(since);
}

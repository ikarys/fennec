import type { Job } from "../api/factory-types";
import { Trail } from "./Trail";

/** Who passes a work to whom, and what each one did. */
export function WorkflowPart({ job }: { job: Job }) {
  return <Trail turns={job.trail} />;
}

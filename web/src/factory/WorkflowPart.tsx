import { lazy, Suspense } from "react";
import type { Job } from "../api/factory-types";
import { Card } from "../ui/Card";
import { Trail } from "./Trail";

/** Heavy, and seldom needed: it is loaded when it is looked at. */
const LiveCanvas = lazy(async () => ({ default: (await import("../canvas/LiveCanvas")).LiveCanvas }));

/** Who passes a work to whom, and what each one did. */
export function WorkflowPart({ job }: { job: Job }) {
  return (
    <Card icon="workflow" title={job.flow || job.face.name}>
      <Suspense>{job.canvas !== null && <LiveCanvas canvas={job.canvas} />}</Suspense>
      <Trail turns={job.trail} />
    </Card>
  );
}

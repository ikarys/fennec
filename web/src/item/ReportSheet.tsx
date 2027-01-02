import type { Proof, Report, Sheet } from "../api/types";
import { WorkFold } from "../steps/WorkFold";
import { Card } from "../ui/Card";
import { Fold } from "../ui/Fold";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import { Markdown } from "../ui/Markdown";
import { took } from "../ui/text";
import { Agreed } from "./PlanParts";
import { TaskList, Track } from "./Tasks";
import "./sheets.css";

/** Props for {@link ReportSheet}. */
export interface ReportSheetProps {
  sheet: Extract<Sheet, { kind: "report" }>;
  /** A team did it. */
  team: boolean;
}

/** The result of a work: what it gives, what proves it, what was lost or chosen on the way. */
export function ReportSheet({ sheet: { frame, progress, report, started, ended }, team }: ReportSheetProps) {
  return (
    // The card below asks the question itself when it comes with answers.
    <Card icon={report.went_wrong ? "alert" : "tasks"} title={report.options.length === 0 ? report.heading : "So far"}>
      <Track progress={progress} time={ended ? `Took ${took(started, ended)}` : ""} />
      {progress.lists && <TaskList progress={progress} />}
      <div className="sheet">
        <Done lines={report.done} />
        <Gone removed={report.removed} />
        {progress.work !== null && <WorkFold work={progress.work} />}
        {report.proof.length > 0 && <Proofs proofs={report.proof} />}
        {report.evidence !== "" && (
          <Fold summary={report.evidence_label} open={report.went_wrong}>
            <pre>
              <code>{report.evidence}</code>
            </pre>
          </Fold>
        )}
        <Choices report={report} />
        <Agreed frame={frame} team={team} />
      </div>
    </Card>
  );
}

/** What was done, folded when it takes more than a line. */
function Done({ lines }: { lines: string[] }) {
  if (lines.length === 0) return null;
  if (lines.length === 1) return <p>{lines[0]}</p>;
  return (
    <Fold summary="What was done">
      <Lines lines={lines} />
    </Fold>
  );
}

/** How each degree of trust is drawn. */
const TRUST: Record<Proof["trust"], IconName> = { verified: "proof", judged: "warning", failed: "alert" };

/** What proves the result, and how far to trust it. */
function Proofs({ proofs }: { proofs: Proof[] }) {
  return (
    <div className="proofs">
      {proofs.map((proof, at) => (
        <div key={at} className={`proof proof--${proof.trust}`}>
          <Icon name={TRUST[proof.trust]} />
          <dl>
            <dt>{proof.label}</dt>
            <dd>
              <Markdown text={proof.text} inline />
              {proof.command !== "" && (
                <div>
                  <code>{proof.command}</code>
                </div>
              )}
            </dd>
          </dl>
        </div>
      ))}
    </div>
  );
}

/** What the user no longer has: before any proof, which says nothing of it. */
function Gone({ removed }: { removed: Report["removed"] }) {
  if (removed === null) return <p>I could not check whether something you had is gone. Look at the files below.</p>;
  if (removed.length === 0) return null;
  return (
    <section className="gone">
      <h3>
        <Icon name="warning" />
        What is gone
      </h3>
      <Lines lines={removed} />
    </section>
  );
}

/** What was decided without the user. */
function Choices({ report }: { report: Report }) {
  return (
    <>
      {report.choices.length > 0 && (
        <Fold summary={report.choices_label}>
          <Lines lines={report.choices} />
        </Fold>
      )}
      {report.list_changes.length > 0 && (
        <>
          <h3>Changes to the list</h3>
          <Lines lines={report.list_changes} />
        </>
      )}
    </>
  );
}

/** A plain list. */
function Lines({ lines }: { lines: string[] }) {
  return (
    <ul>
      {lines.map((line, at) => (
        <li key={at}>{line}</li>
      ))}
    </ul>
  );
}

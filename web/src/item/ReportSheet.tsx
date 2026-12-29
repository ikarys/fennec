import type { Proof, Report, Sheet } from "../api/types";
import { Fold } from "../ui/Fold";
import { Icon } from "../ui/Icon";
import type { IconName } from "../ui/Icon";
import { Markdown } from "../ui/Markdown";
import { took } from "../ui/text";
import { Tasks } from "./Tasks";
import "./sheets.css";

/** Props for {@link ReportSheet}. */
export interface ReportSheetProps {
  sheet: Extract<Sheet, { kind: "report" }>;
  /** Already talked past: it is history, not a decision. */
  past: boolean;
}

/** The result of a work: what it gives, what proves it, what was lost or chosen on the way. */
export function ReportSheet({ sheet: { progress, report, started, ended }, past }: ReportSheetProps) {
  const asks = report.options.length > 0 && !past;
  return (
    <>
      <Tasks progress={progress} time={ended ? `Took ${took(started, ended)}` : ""} />
      <section className="sheet">
        {/* The card below asks the question itself when it comes with answers. */}
        {!asks && <h2>{report.heading}</h2>}
        <Done lines={report.done} />
        {report.proof.length > 0 && <Proofs proofs={report.proof} />}
        {report.evidence !== "" && (
          <Fold summary={report.evidence_label} open={report.went_wrong}>
            <pre>
              <code>{report.evidence}</code>
            </pre>
          </Fold>
        )}
        <Losses report={report} />
      </section>
    </>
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

/** What the user no longer has, and what was decided without them. */
function Losses({ report }: { report: Report }) {
  return (
    <>
      {report.removed === null && (
        <p>I could not check whether something you had is gone. Look at the files below.</p>
      )}
      {report.removed !== null && report.removed.length > 0 && (
        <>
          <h3>What is gone</h3>
          <Lines lines={report.removed} />
        </>
      )}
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

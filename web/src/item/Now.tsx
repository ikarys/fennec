import type { Item } from "../api/types";
import { QuestionsCard } from "../questions/QuestionsCard";
import type { ItemPageProps } from "./ItemPage";
import { PlanSheet } from "./PlanSheet";
import { PreparedSheet } from "./PreparedSheet";
import { ReportSheet } from "./ReportSheet";
import { ResultBoard } from "./ResultBoard";
import { WorkSheet } from "./WorkSheet";

/** Props for {@link Now}. */
export interface NowProps {
  item: Item;
  act: ItemPageProps["act"];
}

/** What stands now: what another session prepared, the plan, the work, or its result. */
export function Now({ item: { prepared, sheet, live, crew, job, filing }, act }: NowProps) {
  if (prepared !== null) return <PreparedSheet prepared={prepared} act={act} />;
  switch (sheet?.kind) {
    case undefined:
      return null;
    case "plan":
      return (
        <PlanSheet
          frame={sheet.frame}
          provesNothing={sheet.proves_nothing}
          crew={crew}
          filing={filing}
          onFiling={(to) => act("settings", { filing: to })}
          onGo={() => {
            // Asked here, where it makes sense: the user is about to leave.
            if ("Notification" in window && Notification.permission === "default") void Notification.requestPermission();
            return act("start");
          }}
          onDrop={() => act("cancel")}
        />
      );
    case "work":
      return <WorkSheet sheet={sheet} team={job !== null} live={live} />;
    case "report": {
      const { heading: q, options, picture } = sheet.report;
      const { board } = sheet;
      return (
        <>
          {board !== null && <ResultBoard board={board} onVerdict={(verdict) => act("verdict", verdict)} />}
          {/* A board that asks says already why it stands there. */}
          {(board === null || board.asks === "") && <ReportSheet sheet={sheet} team={job !== null} />}
          {board === null && options.length > 0 && (
            <QuestionsCard
              key={q}
              questions={[{ tag: "", q, why: "", options, picture }]}
              onSubmit={([text]) => act("messages", { text })}
            />
          )}
        </>
      );
    }
  }
}

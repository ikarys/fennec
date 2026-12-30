import type { Item } from "../api/types";
import { QuestionsCard } from "../questions/QuestionsCard";
import type { ItemPageProps } from "./ItemPage";
import { PlanSheet } from "./PlanSheet";
import { PreparedSheet } from "./PreparedSheet";
import { ReportSheet } from "./ReportSheet";
import { WorkSheet } from "./WorkSheet";

/** Props for {@link Now}. */
export interface NowProps {
  item: Item;
  act: ItemPageProps["act"];
}

/** What stands now: what another session prepared, the plan, the work, or its result. */
export function Now({ item: { prepared, sheet, live, files_url: filesUrl }, act }: NowProps) {
  if (prepared !== null) return <PreparedSheet prepared={prepared} act={act} />;
  switch (sheet?.kind) {
    case undefined:
      return null;
    case "plan":
      return (
        <PlanSheet
          frame={sheet.frame}
          provesNothing={sheet.proves_nothing}
          onGo={() => {
            // Asked here, where it makes sense: the user is about to leave.
            if ("Notification" in window && Notification.permission === "default") void Notification.requestPermission();
            return act("start");
          }}
          onDrop={() => act("cancel")}
        />
      );
    case "work":
      return <WorkSheet sheet={sheet} live={live} />;
    case "report": {
      const { heading: q, options, picture } = sheet.report;
      return (
        <>
          <ReportSheet sheet={sheet} />
          {options.length > 0 && (
            <QuestionsCard
              key={q}
              questions={[{ tag: "", q, why: "", options, picture }]}
              filesUrl={filesUrl}
              onSubmit={([text]) => act("messages", { text })}
            />
          )}
        </>
      );
    }
  }
}

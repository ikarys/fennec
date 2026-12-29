import { useState } from "react";
import type { ReactNode } from "react";
import { arrange } from "../api/client";
import type { Action, Decision } from "../api/client";
import type { Accepted, Item, Sheet } from "../api/types";
import { QuestionsCard } from "../questions/QuestionsCard";
import { ApprovalCard } from "../review/ApprovalCard";
import { DiscardDialog } from "../review/DiscardDialog";
import { Icon } from "../ui/Icon";
import { ago } from "../ui/text";
import { GroupPicker } from "./GroupPicker";
import { Log } from "./Log";
import { PlanSheet } from "./PlanSheet";
import { ReportSheet } from "./ReportSheet";
import { WorkSheet } from "./WorkSheet";
import "./ItemPage.css";

/** Props for {@link ItemPage}. */
export interface ItemPageProps {
  item: Item;
  /** Does something in this conversation. */
  act: (action: Action, body?: object) => Promise<unknown>;
  accept: (decision: Decision) => Promise<Accepted | undefined>;
}

/** One conversation: where it stands, what it asks, then what was said. */
export function ItemPage({ item, act, accept }: ItemPageProps) {
  const [discarding, setDiscarding] = useState(false);
  const { standing, sheet, approval, activity } = item;
  const past = item.sheet_at !== null;
  const shown = sheet && <SheetOf sheet={sheet} past={past} filesUrl={item.files_url} act={act} />;
  return (
    <>
      <header>
        <h2 className="item__title">{item.title || "Untitled"}</h2>
        <div className="item__meta">
          {standing.badge !== "" && <span className={`item__badge tone--${standing.tone}`}>{standing.badge}</span>}
          <span>{[item.meta, ago(item.updated)].join(" · ")}</span>
          <GroupPicker
            group={item.group}
            groups={item.groups}
            onPick={(group) => act("settings", { group })}
            onNew={async (name) => {
              await arrange("groups", { project: item.project.key, name });
              await act("settings", { group: name });
            }}
          />
        </div>
      </header>
      {item.questions.length > 0 && (
        <QuestionsCard
          key={item.questions.map((question) => question.q).join("\n")}
          questions={item.questions}
          filesUrl={item.files_url}
          onSubmit={(answers) => act("answers", { answers })}
          onCancel={() => act("cancel")}
        />
      )}
      {!past && shown}
      {activity !== null && (
        <p className="item__activity" aria-live="polite" title={activity.raw}>
          <Icon name="work" spins />
          {activity.plain}
        </p>
      )}
      {approval !== null && (
        <ApprovalCard
          id={item.id}
          approval={approval}
          version={item.updated}
          onAccept={accept}
          onDiscard={() => setDiscarding(true)}
          onPropose={() => act("proposal")}
          onAutoCommit={(on) => act("settings", { auto_commit: on })}
        />
      )}
      <Log
        messages={item.messages}
        folded={item.log_folded}
        inset={item.sheet_at === null ? null : { at: item.sheet_at, content: shown }}
      />
      {discarding && <DiscardDialog onDiscard={() => act("discard")} onClose={() => setDiscarding(false)} />}
    </>
  );
}

interface SheetOfProps {
  sheet: Sheet;
  past: boolean;
  filesUrl: string;
  act: ItemPageProps["act"];
}

/** What stands now and what is asked of the user. */
function SheetOf({ sheet, past, filesUrl, act }: SheetOfProps): ReactNode {
  switch (sheet.kind) {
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
      return <WorkSheet sheet={sheet} />;
    case "report": {
      const { heading: q, options, picture } = sheet.report;
      return (
        <>
          <ReportSheet sheet={sheet} past={past} />
          {options.length > 0 && !past && (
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

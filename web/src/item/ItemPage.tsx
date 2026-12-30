import { useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { arrange } from "../api/client";
import type { Action, Decision } from "../api/client";
import type { Accepted, Item, ModelStatus, Part, Tab } from "../api/types";
import { WorkflowPart } from "../factory/WorkflowPart";
import { Portrait } from "../factory/Portrait";
import { Preview } from "../preview/Preview";
import { usePreview } from "../preview/usePreview";
import { QuestionsCard } from "../questions/QuestionsCard";
import { ApprovalCard } from "../review/ApprovalCard";
import { DiscardDialog } from "../review/DiscardDialog";
import { useDraft } from "../review/useDraft";
import { Card } from "../ui/Card";
import { Icon } from "../ui/Icon";
import { FilesContext, Markdown } from "../ui/Markdown";
import { ago } from "../ui/text";
import { GroupPicker } from "./GroupPicker";
import { Log } from "./Log";
import { Now } from "./Now";
import { Beside } from "./PreparedSheet";
import { Tabs } from "./Tabs";
import { TaskList } from "./Tasks";
import { Tokens } from "./Tokens";
import "./ItemPage.css";

/** Props for {@link ItemPage}. */
export interface ItemPageProps {
  item: Item;
  /** `null` when it does not answer. */
  model: ModelStatus | null;
  /** Does something in this conversation. */
  act: (action: Action, body?: object) => Promise<boolean>;
  /** Goes on another way from a message, in a new session. */
  fork: (at: number) => Promise<unknown>;
  accept: (decision: Decision) => Promise<Accepted | undefined>;
  /** Starts the session this one prepared. */
  begin: (id: string) => Promise<unknown>;
}

/** For a file the agent speaks of when nothing else can be looked at. */
const UNLISTED: Tab = { part: "preview", label: "Preview", count: null };

/** One conversation: where it stands, then one part of it at a time. What is asked of the user is in front. */
export function ItemPage({ item, model, act, fork, accept, begin }: ItemPageProps) {
  const [discarding, setDiscarding] = useState(false);
  // A choice holds for one phase: the next one puts what matters then in front.
  const [chosen, setChosen] = useState({ part: item.front, phase: "" });
  const body = useRef<HTMLDivElement>(null);
  const preview = usePreview(item);
  const { standing, activity, approval, sheet, front } = item;
  const draft = useDraft(approval !== null);

  const listed = item.tabs.some((tab) => tab.part === "preview");
  const tabs = listed || preview.view === null ? item.tabs : [...item.tabs, UNLISTED];
  const part = chosen.phase === item.phase && tabs.some((tab) => tab.part === chosen.part) ? chosen.part : front;
  const go = (to: Part): void => setChosen({ part: to, phase: item.phase });

  // The log is read from its last message, the rest from the top; a refresh keeps the place.
  const place = part === "log" ? `log ${item.messages.length}` : `${part} ${item.phase}`;
  useLayoutEffect(() => {
    const view = body.current;
    const last = part === "log" ? view?.querySelector<HTMLElement>(".said:last-child") : undefined;
    if (view !== null) view.scrollTop = last?.offsetTop ?? 0;
  }, [place, part]);

  const review = approval !== null && (
    <ApprovalCard
      id={item.id}
      approval={approval}
      draft={draft}
      version={item.updated}
      onAccept={accept}
      onDiscard={() => setDiscarding(true)}
      onPropose={() => act("proposal")}
      onAutoCommit={(on) => act("settings", { auto_commit: on })}
      onFiles={part === "files" ? undefined : () => go("files")}
    />
  );
  const views: Record<Part, () => ReactNode> = {
    now: () => <Now item={item} act={act} />,
    preview: () =>
      preview.view && (
        <Preview
          id={item.id}
          view={preview.view}
          pages={item.pages}
          app={item.app}
          onPick={preview.show}
          onReload={preview.reload}
          onRun={(order) => act("app", { do: order })}
        />
      ),
    files: () => review,
    tasks: () =>
      sheet?.kind === "report" && (
        <Card icon="tasks" title="Tasks">
          <TaskList progress={sheet.progress} />
        </Card>
      ),
    workflow: () => item.job && <WorkflowPart job={item.job} />,
    log: () => <Log messages={item.messages} goBack={{ fork, replay: (at, text) => act("replay", { at, text }) }} />,
  };
  const show = (path: string): void => {
    preview.show(path);
    go("preview");
  };
  return (
    <FilesContext value={{ url: item.files_url, show }}>
      <header className="item__head">
        <h2 className="item__title">{item.title || "Untitled"}</h2>
        <div className="item__meta">
          {standing.badge !== "" && <span className={`item__badge tone--${standing.tone}`}>{standing.badge}</span>}
          <span>{[item.meta, ago(item.updated)].join(" · ")}</span>
          {item.usage !== null && <Tokens usage={item.usage} model={model} />}
          {item.job === null ? (
            <GroupPicker
              group={item.group}
              groups={item.groups}
              onPick={(group) => act("settings", { group })}
              onNew={async (name) => {
                await arrange("groups", { project: item.project.key, name });
                await act("settings", { group: name });
              }}
            />
          ) : (
            <span className="item__who">
              <Portrait face={item.job.face} />
              {[item.job.face.name, item.job.flow].filter((part) => part !== "").join(", ")}
            </span>
          )}
        </div>
      </header>
      <Tabs tabs={tabs} current={part} onPick={go} />
      <div ref={body} className={`item__body item__body--${part}`}>
        {/* Hidden, not removed: what is being typed stays while another part is looked at. The log takes no typing. */}
        <div hidden={part !== front}>
          {(part === front || front !== "log") && views[front]()}
          {item.questions.length > 0 && (
            <QuestionsCard
              key={item.questions.map((question) => question.q).join("\n")}
              questions={item.questions}
              filesUrl={item.files_url}
              onSubmit={(answers) => act("answers", { answers })}
              onCancel={() => act("cancel")}
            />
          )}
        </div>
        {part === front ? approval?.later === false && review : views[part]()}
      </div>
      {activity !== null && (
        <p className="item__said item__said--now" aria-live="polite" title={activity.raw}>
          <Icon name="work" spins />
          {activity.plain}
        </p>
      )}
      {item.reply !== null && part !== "log" && (
        <p className="item__said">
          <button type="button" title="Read it in the log" onClick={() => go("log")}>
            <Icon name="talk" />
            Read
          </button>
          <Markdown text={item.reply} inline />
        </p>
      )}
      {item.beside !== null && <Beside session={item.beside} onStart={begin} />}
      {discarding && <DiscardDialog onDiscard={() => act("discard")} onClose={() => setDiscarding(false)} />}
    </FilesContext>
  );
}

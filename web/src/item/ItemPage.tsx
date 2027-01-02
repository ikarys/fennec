import { useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { arrange, keepCommand } from "../api/client";
import type { Action, Decision } from "../api/client";
import type { Accepted, Item, Part, Tab } from "../api/types";
import { SessionActs } from "../care/SessionActs";
import type { Keep } from "../care/SessionActs";
import type { Keeping } from "../commands/KeepDialog";
import { WorkflowPart } from "../factory/WorkflowPart";
import { Portrait } from "../factory/Portrait";
import { Preview } from "../preview/Preview";
import { usePreview } from "../preview/usePreview";
import { QuestionsCard } from "../questions/QuestionsCard";
import { ApprovalCard } from "../review/ApprovalCard";
import { ApprovalLine } from "../review/ApprovalLine";
import { FiledCard } from "../review/FiledCard";
import { DiscardDialog } from "../review/DiscardDialog";
import { useDraft } from "../review/useDraft";
import { ServersButton } from "../servers/ServersButton";
import { SessionContext } from "../steps/session";
import { ErrandCard } from "../terminal/ErrandCard";
import { CloseSide } from "../split/CloseSide";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { FlairIcon, ProjectMark } from "../ui/Flair";
import { Icon } from "../ui/Icon";
import { FilesContext, Markdown } from "../ui/Markdown";
import { NameField } from "../ui/NameField";
import { ago } from "../ui/text";
import { useFollow } from "../ui/useFollow";
import { useFootSeen } from "../ui/useFootSeen";
import { GroupPicker } from "./GroupPicker";
import { Log } from "./Log";
import { Now } from "./Now";
import { Beside } from "./PreparedSheet";
import type { GoBack } from "./Said";
import { Tabs } from "./Tabs";
import { TaskList } from "./Tasks";
import "./ItemPage.css";

/** Props for {@link ItemPage}. */
export interface ItemPageProps {
  item: Item;
  /** The message to go to, named by its time. Another object goes there again. */
  aim?: { at: number } | null;
  /** Pictures are shown in the text, not only linked. */
  pictures: boolean;
  /** Does something in this conversation. */
  act: (action: Action, body?: object) => Promise<boolean>;
  /** Goes on another way from a message, in a new session. */
  fork: (at: number) => Promise<unknown>;
  accept: (decision: Decision) => Promise<Accepted | undefined>;
  /** Starts the session this one prepared. */
  begin: (id: string) => Promise<unknown>;
  /** What keeps the sessions in order. */
  keep: Keep;
  /** The terminal of the user, beside the session. `null` where there is none. */
  terminal: { open: boolean; show: () => void; hide: () => void; watch: (server: number) => void } | null;
  /** The place beside the session, for its preview or its files. `null` where there is none. */
  side: Side | null;
  /** Gives its room to the session beside. Absent when it is alone. */
  onClose?: () => void;
}

/** What stands beside the chat: its preview, or its files. */
export interface Side {
  open: "preview" | "files" | null;
  /** Where it is drawn, once it is there. */
  slot: HTMLElement | null;
  /** What is looked at there, "" for nothing. */
  path: string;
  /** Opens the preview there, on this file. */
  show: (path: string) => void;
  /** Opens the files there. */
  review: () => void;
  hide: () => void;
}

/** For a file the agent speaks of when nothing else can be looked at. */
const UNLISTED: Tab = { part: "preview", label: "Preview", count: null, calls: false };

/** One conversation: where it stands, then one part of it at a time. What is asked of the user is in front. */
export function ItemPage({ item, aim = null, pictures, act, fork, accept, begin, keep, terminal, side, onClose }: ItemPageProps) {
  const [discarding, setDiscarding] = useState(false);
  const [naming, setNaming] = useState(false);
  // A choice holds for one phase: the next one puts what matters then in front.
  const [chosen, setChosen] = useState({ part: item.front, phase: "" });
  const beside = side?.open === "preview" ? side : null;
  const apart = side?.open === "files" ? side : null;
  const preview = usePreview(item, beside?.path);
  const { standing, activity, live, messages, approval, sheet, front } = item;
  const { hold, seen } = useFootSeen();
  const draft = useDraft(approval !== null, approval?.lost ?? []);

  const listed = item.tabs.some((tab) => tab.part === "preview");
  const tabs = listed || preview.view === null ? item.tabs : [...item.tabs, UNLISTED];
  const part = chosen.phase === item.phase && tabs.some((tab) => tab.part === chosen.part) ? chosen.part : front;
  const go = (to: Part): void => {
    // Each one at one place at a time.
    if (to === "preview") beside?.hide();
    if (to === "files") apart?.hide();
    setChosen({ part: to, phase: item.phase });
  };

  // Something comes: the log stays at its end. Then the answer is read from its start.
  const awaits = live !== null || messages.at(-1)?.role === "user";
  const { view, following, onScroll, onClick, follow, goTo } = useFollow<HTMLDivElement>(part === "log" && awaits);
  const answer = (): void => goTo(view.current?.querySelector<HTMLElement>(".said:nth-last-child(1 of :not(.said--system))")?.offsetTop ?? 0);
  // What puts the view elsewhere: another part, another request in the log, another phase in the rest.
  const request = messages.findLast(({ role, note }) => role === "user" && note === "");
  const place = part === "log" ? `log ${request?.at}` : `${part} ${item.phase}`;
  useLayoutEffect(() => {
    if (part !== "log") goTo(0);
    else if (awaits) follow();
    else answer();
  }, [place]);
  useLayoutEffect(() => {
    // Who went up is reading something else.
    if (part === "log" && !awaits && following) answer();
  }, [awaits]);
  // Last: it wins over the two above.
  const reached = useRef<typeof aim>(null);
  useLayoutEffect(() => {
    if (aim === null || reached.current === aim) return;
    if (part !== "log") {
      go("log");
      return;
    }
    reached.current = aim;
    const message = view.current?.querySelector<HTMLElement>(".said--found");
    if (message) goTo(message.offsetTop);
  }, [aim, part]);

  const always = item.can_always ? () => act("settings", { filing: "session" }) : undefined;
  const review = approval !== null && (
    <ApprovalCard
      id={item.id}
      approval={approval}
      draft={draft}
      version={item.updated}
      onAccept={accept}
      onAlways={always}
      onDiscard={() => setDiscarding(true)}
      onRefresh={() => act("refresh")}
      onPropose={() => act("proposal")}
      onRemarks={
        item.factory
          ? undefined
          : async (remarks) => {
              const sent = await act("remarks", remarks);
              if (sent) go("log");
              return sent;
            }
      }
      onAutoCommit={(on) => act("settings", { auto_commit: on })}
      onFiles={part === "files" || apart ? undefined : () => go("files")}
    />
  );
  const keeping: Keeping = {
    project: item.project.folder !== "",
    save: (command) => keepCommand({ id: item.id, folder: "" }, command),
  };
  const goBack: GoBack = {
    fork,
    replay: (at, text, files) => act("replay", { at, text, files }),
    plan: () => act("handoff", { again: true }),
    askFirst: () => act("settings", { filing: "ask" }),
    restore: () => act("restore"),
    files: () => go("files"),
    keepFact: (at, offer, keep) => act("keep", { at, offer, keep }),
  };
  /** Shows a file where the preview is: beside, or in its own part. */
  const show = (path: string): void => {
    preview.show(path);
    if (beside) beside.show(path);
    else go("preview");
  };
  const has = (one: Part): boolean => tabs.some((tab) => tab.part === one);
  /** Puts what is looked at beside the chat, the preview on the same file, or takes it away. */
  const split = (): void => {
    if (side?.open) return side.hide();
    if (part === "preview" || part === "files") go("log");
    if (part === "files" || !has("preview")) side?.review();
    else side?.show(preview.view?.path ?? "");
  };
  const looked = (
    <Preview
      id={item.id}
      view={preview.view}
      pages={item.pages}
      app={item.app}
      onPick={show}
      onReload={preview.reload}
      held={item.care?.held ?? "The files of a work go with it"}
      onDelete={(path) => act("delete", { path })}
      onClose={() => {
        preview.close();
        beside?.show("");
      }}
      onReveal={(path) => act("reveal", { path })}
      onRun={(order) => act("app", { do: order })}
      onHide={beside?.hide}
    />
  );
  const views: Record<Part, () => ReactNode> = {
    now: () => <Now item={item} act={act} />,
    preview: () => looked,
    files: () => (
      <>
        {review}
        {/* A newer one came: this one starts again, folded. */}
        {item.filed.map((filed, at) => (
          <FiledCard key={`${filed.id} ${at === 0}`} id={item.id} filed={filed} onUndo={() => act("undo", { filed: filed.id })} />
        ))}
      </>
    ),
    tasks: () =>
      sheet?.kind === "report" && (
        <Card icon="tasks" title="Tasks">
          <TaskList progress={sheet.progress} />
        </Card>
      ),
    workflow: () => item.job && <WorkflowPart job={item.job} />,
    log: () => <Log messages={messages} found={aim?.at} live={live} goBack={goBack} keeping={keeping} />,
  };
  return (
    <SessionContext value={item.id}>
      <FilesContext value={{ url: item.files_url, version: item.pages_at, show, pictures }}>
        <header className="item__head" data-hue={item.project.mark.hue}>
          <div className="item__name">
            <ProjectMark mark={item.project.mark} />
            {naming ? (
              <NameField label="Session name" initial={item.title} onName={(name) => keep.rename(item.id, name)} onClose={() => setNaming(false)} />
            ) : (
              <h2 className="item__title" title={item.title}>{item.title || "Untitled"}</h2>
            )}
            {item.care !== null && !naming && (
              <SessionActs id={item.id} title={item.title} care={item.care} keep={keep} onRename={() => setNaming(true)} />
            )}
            <span className="item__tools">
              {item.project.folder !== "" && (
                <Button kind="icon" title="Open the folder" onPress={() => act("reveal", { path: "" })}>
                  <Icon name="folder" />
                </Button>
              )}
              {side !== null && (has("preview") || has("files")) && (
                <span className="item__split">
                  <Button kind="icon" hot="v" title={side.open ? "Close the split" : "Split view"} onPress={split}>
                    <Icon name="split" />
                  </Button>
                </span>
              )}
              {terminal !== null && item.servers !== null && (
                <ServersButton id={item.id} servers={item.servers} onOrder={(order) => act("servers", order)} onOutput={terminal.watch} />
              )}
              {terminal !== null && (
                <Button kind="icon" title={terminal.open ? "Hide the terminal" : "Open a terminal"} onPress={terminal.open ? terminal.hide : terminal.show}>
                  <Icon name="terminal" />
                </Button>
              )}
              {onClose !== undefined && <CloseSide onClose={onClose} />}
            </span>
          </div>
          <div className="item__meta">
            {standing.badge !== "" && <span className={`item__badge tone--${standing.tone}`}>{standing.badge}</span>}
            {item.care?.archived && <span className="item__badge tone--calm">Archived</span>}
            <span>
              <FlairIcon hue="teal" name="folder" />
              {[item.meta, ago(item.updated)].join(" · ")}
            </span>
            {item.guide !== null && (
              <button type="button" className="item__guide" title={item.guide.note} onClick={() => item.guide && show(item.guide.path)}>
                {item.guide.path}
              </button>
            )}
            {!item.factory || item.job === null ? (
              <GroupPicker
                group={item.group}
                groups={item.groups}
                above={item.above}
                heads={item.heads}
                onPick={(group) => act("settings", { group })}
                onUnder={(under) => act("settings", { under })}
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
        <div ref={view} className={`item__body item__body--${part}`} onScroll={onScroll} onClick={onClick}>
          {/* Hidden, not removed: what is being typed stays while another part is looked at. The log takes no typing. */}
          <div hidden={part !== front}>
            {(part === front || front !== "log") && views[front]()}
            {item.questions.length > 0 && (
              <QuestionsCard
                key={item.questions.map((question) => question.q).join("\n")}
                questions={item.questions}
                onSubmit={(answers) => act("answers", { answers })}
                onCancel={() => act("cancel")}
              />
            )}
          </div>
          {part === front ? approval?.asks && !approval.brief && !apart && <div ref={hold}>{review}</div> : views[part]()}
        </div>
        {part === "log" && live !== null && !following && (
          <div className="item__follow">
            <Button kind="plain" title="Stay on what it does now" onPress={follow}>
              <Icon name="down" />
              Follow
            </Button>
          </div>
        )}
        {/* The log already shows it, line by line. */}
        {activity !== null && (part !== "log" || live === null) && (
          <p className="item__said item__said--now" aria-live="polite" title={activity.raw}>
            <Icon name="work" spins />
            {live?.line ?? activity.plain}
          </p>
        )}
        {item.reply !== null && part !== "log" && (
          <p className="item__said">
            <button type="button" title="Read it in the chat" onClick={() => go("log")}>
              <Icon name="talk" />
              Read
            </button>
            <Markdown text={item.reply} inline />
          </p>
        )}
        {/* Wherever one looks, except where the files are decided one by one, or once their card is in sight. */}
        {approval?.asks && part !== "files" && !apart && (approval.brief || part !== front || !seen) && (
          <ApprovalLine approval={approval} out={draft.out} onAccept={accept} onAlways={always} onDiscard={() => setDiscarding(true)} onRefresh={() => act("refresh")} onSee={() => go("files")} />
        )}
        {live?.asks && (
          <ErrandCard
            key={live.asks.number}
            errand={live.asks}
            onWord={async (word) => {
              if ((await act("errand", { number: live.asks?.number, word })) && word === "terminal") terminal?.show();
            }}
          />
        )}
        {item.beside !== null && <Beside session={item.beside} onStart={begin} />}
        {beside?.slot && createPortal(looked, beside.slot)}
        {apart?.slot &&
          createPortal(
            <section className="item__apart" aria-label="Files">
              <header>
                <Icon name="files" />
                <b>Files</b>
                <Button kind="icon" title="Hide the files" onPress={apart.hide}>
                  <Icon name="close" />
                </Button>
              </header>
              <div className="item__body">{views.files()}</div>
            </section>,
            apart.slot,
          )}
        {discarding && <DiscardDialog task={item.has_task} onDiscard={(done) => act("discard", { done })} onClose={() => setDiscarding(false)} />}
      </FilesContext>
    </SessionContext>
  );
}

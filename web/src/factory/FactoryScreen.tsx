import { lazy, Suspense, useState } from "react";
import type { ReactNode } from "react";
import * as api from "../api/client";
import type { Look } from "../api/client";
import type { Tree } from "../api/types";
import { openFactory, openWork } from "../app/useAddress";
import { Button } from "../ui/Button";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { Field } from "../ui/Field";
import { Icon } from "../ui/Icon";
import { useFlag } from "../ui/useFlag";
import { AgentRules } from "./AgentRules";
import { GiveLine } from "./GiveLine";
import { Portrait } from "./Portrait";
import { actOnWork, openLine } from "./rowActs";
import { TaskPage } from "./TaskPage";
import { Tasks } from "./Tasks";
import { TeamList } from "./TeamList";
import { useFactory } from "./useFactory";
import { Works } from "./Works";
import "./FactoryScreen.css";

/** Heavy, and seldom needed: it is loaded when a workflow is opened. */
const CanvasEditor = lazy(async () => ({ default: (await import("../canvas/CanvasEditor")).CanvasEditor }));

/** Props for {@link FactoryScreen}. */
export interface FactoryScreenProps {
  /** It is on screen. Hidden, it keeps what is being typed and reads nothing. */
  shown: boolean;
  /** What is looked at: "" for everything, `agent/…`, `flow/…`, `task/…` or `work/…`. */
  at: string;
  tree: Tree | null;
  /** The page of the work that is open, else `null`. */
  work: ReactNode;
  /** What stays at the bottom of the team. */
  foot: ReactNode;
}

/** The factory: agents that work without a session. The user sets them up, leaves, and comes back to decide. */
export function FactoryScreen({ shown, at, tree, work, foot }: FactoryScreenProps) {
  const [kind = "", id = ""] = at.split("/");
  const [columns, turn] = useFlag("tasksInColumns");
  const [project, setProject] = useState("");
  // Until a work is read, everything is there.
  const all = kind === "" || kind === "work";
  const look: Look = all ? { columns: columns ? "true" : "false", project } : { [kind]: id };
  const { factory, error, run } = useFactory(shown, look, tree);
  const [removing, setRemoving] = useState(false);
  /** The one that was just added: its name is ready to be typed. */
  const [added, setAdded] = useState("");
  if (factory === null) return <div className="app__sessions factory" hidden={!shown} />;

  // What is read is late by one answer: the page of something else is not shown under this name.
  const agent = kind === "agent" && factory.agent?.id === id ? factory.agent : null;
  const flow = kind === "flow" && factory.flow?.id === id ? factory.flow : null;
  const task = kind === "task" && factory.task?.id === id ? factory.task : null;
  const add = async (what: "agents" | "flows", look: "agent" | "flow"): Promise<void> => {
    const made = await run(() => api.manage(what));
    if (made === undefined) return;
    setAdded(made);
    openFactory(`${look}/${made}`);
  };
  const own = `${kind}s/${id}`;
  const name = (agent ?? flow)?.name ?? "";
  const remove = (
    <Button kind="danger" onPress={() => setRemoving(true)}>
      <Icon name="drop" />
      Remove
    </Button>
  );
  const rename = (to: string) => run(() => api.manage(own, agent ? { name: to } : { do: "rename", name: to }));
  const title = (
    <h2 key={id} className="factory__name">
      <Field label="Name" value={name} autoFocus={added === id} onSave={rename} />
    </h2>
  );
  const turnOn = (on: boolean) => run(() => api.manage(`${own}/on`, { on }));
  return (
    <div className={at === "" ? "app__sessions factory" : "app__sessions app__sessions--open factory"} hidden={!shown}>
      <TeamList
        factory={factory}
        current={at}
        onLook={openFactory}
        onHire={() => add("agents", "agent")}
        onDraw={() => add("flows", "flow")}
        foot={foot}
      />
      <section className="app__work">
        {at !== "" && (
          <button type="button" className={work === null ? "app__back" : "app__back app__back--always"} onClick={() => openFactory()}>
            <Icon name="chevron" />
            Tasks {factory.you > 0 && <em>{factory.you}</em>}
          </button>
        )}
        {work ?? (
          <>
            {all ? (
              <Tasks
                factory={factory}
                error={error}
                run={run}
                columns={columns}
                turn={turn}
                onProject={setProject}
                onTeam={() => run(() => api.manage("start-up"))}
                onAgent={() => add("agents", "agent")}
              />
            ) : (
              <>
                <header className="factory__head">
                  {agent !== null && (
                    <>
                      <Portrait face={agent} size="large" />
                      {title}
                      {agent.can_pause ? (
                        <>
                          <Button kind="plain" onPress={() => run(() => api.manage(`${own}/run`))}>
                            <Icon name="play" />
                            Run it now
                          </Button>
                          <Button kind="plain" onPress={() => turnOn(false)}>
                            <Icon name="pause" />
                            Pause
                          </Button>
                        </>
                      ) : (
                        <Button kind={agent.can_start ? "primary" : "plain"} onPress={() => turnOn(true)}>
                          <Icon name="play" />
                          Start
                        </Button>
                      )}
                      {remove}
                    </>
                  )}
                  {flow !== null && (
                    <>
                      <Icon name="workflow" />
                      {title}
                      {remove}
                    </>
                  )}
                  {task !== null && (
                    <>
                      <h2 className="factory__name">Task</h2>
                      <Button
                        kind="plain"
                        onPress={() => run(() => api.manage(`${own}/done`, { on: !task.done }))}
                      >
                        <Icon name="check" />
                        {task.done ? "Not done after all" : "Mark as done"}
                      </Button>
                      {remove}
                    </>
                  )}
                </header>
                <main className="factory__body">
                  {agent !== null && (
                    <>
                      {agent.why !== "" && (
                        <p className="factory__why">
                          <Icon name="alert" />
                          {agent.why}
                        </p>
                      )}
                      {agent.hint !== "" && <p className="factory__hint">{agent.hint}</p>}
                      <AgentRules
                        key={agent.id}
                        agent={agent}
                        onChange={(change) => run(() => api.manage(own, change))}
                        onLook={openFactory}
                      />
                    </>
                  )}
                  {flow !== null && (
                    <Suspense>
                      <CanvasEditor key={flow.id} flow={flow} error={error} onEdit={(edit) => run(() => api.manage(own, edit))} />
                    </Suspense>
                  )}
                  {task !== null && (
                    <>
                      {error !== "" && (
                        <p className="composer__error" role="alert">
                          {error}
                        </p>
                      )}
                      <TaskPage
                        key={task.id}
                        task={task}
                        give={factory.give}
                        onChange={(change) => run(() => api.manage(own, change))}
                        onRefine={async (wish, signal) => {
                          // A field that was just left is kept first: its words are the ones to reword.
                          await run(async () => undefined);
                          return api.refineTask(task.id, wish, signal);
                        }}
                        onGive={(to) => run(() => api.manage(`${own}/give`, { to }))}
                        onOpen={openLine}
                      />
                    </>
                  )}
                  <Works lots={factory.lots} onOpen={openWork} onAct={(act, of) => run(() => actOnWork(act, of))} />
                </main>
                {task === null && (
                  <footer className="app__foot">
                    <GiveLine
                      give={factory.give}
                      // Beside the drawing, when there is one.
                      error={flow === null ? error : ""}
                      onGive={(to, project, text) => run(() => api.manage("tasks", { to, project, text }))}
                    />
                  </footer>
                )}
              </>
            )}
          </>
        )}
      </section>
      {removing && (
        <ConfirmDialog
          title={task === null ? `Remove ${name}?` : "Remove this task?"}
          yes="Remove"
          no="Keep"
          onConfirm={async () => {
            if ((await run(() => api.manage(`${own}/remove`))) !== undefined) openFactory();
          }}
          onClose={() => setRemoving(false)}
        >
          {task !== null
            ? "Its words are lost. The work it was given to goes on."
            : agent === null
              ? "The works that follow it go on."
              : "The works it has go on. It leaves the workflows it takes part in."}
        </ConfirmDialog>
      )}
    </div>
  );
}

import { lazy, Suspense, useState } from "react";
import type { ReactNode } from "react";
import * as api from "../api/client";
import type { RowAct } from "../api/factory-types";
import type { Tree } from "../api/types";
import { openFactory, openWork } from "../app/useAddress";
import type { Looked } from "../app/useAddress";
import { Button } from "../ui/Button";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { Field } from "../ui/Field";
import { Icon } from "../ui/Icon";
import { AgentRules } from "./AgentRules";
import { GiveLine } from "./GiveLine";
import { Portrait } from "./Portrait";
import { TeamList } from "./TeamList";
import { useFactory } from "./useFactory";
import { Works } from "./Works";
import "./FactoryScreen.css";

/** Heavy, and seldom needed: it is loaded when a workflow is opened. */
const CanvasEditor = lazy(async () => ({ default: (await import("../canvas/CanvasEditor")).CanvasEditor }));

/** What each action of a line asks to the server. */
const ASKED: Record<RowAct, (id: string) => Promise<unknown>> = {
  stop: (id) => api.act(id, "stop"),
  aside: (id) => api.act(id, "discard"),
  first: (id) => api.manage(`works/${id}/first`),
  remove: (id) => api.manage(`works/${id}/remove`),
  run: (id) => api.manage(`agents/${id}/run`),
};

/** Props for {@link FactoryScreen}. */
export interface FactoryScreenProps {
  /** It is on screen. Hidden, it keeps what is being typed and reads nothing. */
  shown: boolean;
  /** What is looked at: "" for everything, `agent/…`, `flow/…` or `work/…`. */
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
  const { factory, error, run } = useFactory(shown, kind === "agent" ? { agent: id } : kind === "flow" ? { flow: id } : {}, tree);
  const [removing, setRemoving] = useState(false);
  /** The one that was just added: its name is ready to be typed. */
  const [added, setAdded] = useState("");
  if (factory === null) return <div className="app__sessions factory" hidden={!shown} />;

  // Until a work is read, everything is there.
  const all = kind === "" || kind === "work";
  // What is read is late by one answer: the page of something else is not shown under this name.
  const agent = kind === "agent" && factory.agent?.id === id ? factory.agent : null;
  const flow = kind === "flow" && factory.flow?.id === id ? factory.flow : null;
  const add = async (what: "agents" | "flows", look: "agent" | "flow"): Promise<void> => {
    const made = await run(() => api.manage(what));
    if (made === undefined) return;
    setAdded(made);
    openFactory(`${look}/${made}` as Looked);
  };
  const [own, name] = [agent ? `agents/${agent.id}` : `flows/${flow?.id}`, (agent ?? flow)?.name ?? ""];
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
  const turn = (on: boolean) => run(() => api.manage(`${own}/on`, { on }));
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
            Factory {factory.you > 0 && <em>{factory.you}</em>}
          </button>
        )}
        {work ?? (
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
                      <Button kind="plain" onPress={() => turn(false)}>
                        <Icon name="pause" />
                        Pause
                      </Button>
                    </>
                  ) : (
                    <Button kind={agent.can_start ? "primary" : "plain"} onPress={() => turn(true)}>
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
              {all && (
                <>
                  <h2 className="factory__name">Factory</h2>
                  <span className="factory__status">{factory.status}</span>
                  {!factory.blank && (
                    <Button
                      kind={factory.halted ? "primary" : "plain"}
                      onPress={() => run(() => api.manage("halt", { on: !factory.halted }))}
                    >
                      <Icon name={factory.halted ? "play" : "pause"} />
                      {factory.halted ? "Resume" : "Pause all"}
                    </Button>
                  )}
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
                  <CanvasEditor key={flow.id} flow={flow} onEdit={(edit) => run(() => api.manage(own, edit))} />
                </Suspense>
              )}
              {factory.blank && all && <Welcome onTeam={() => run(() => api.manage("start-up"))} onAgent={() => add("agents", "agent")} />}
              <Works lots={factory.lots} onOpen={openWork} onAct={(act, of) => run(() => ASKED[act](of))} />
              {!factory.blank && all && factory.lots.length === 0 && (
                <p className="factory__hint">Nothing yet. Give work below, then leave: what needs you will wait here.</p>
              )}
            </main>
            <footer className="app__foot">
              <GiveLine
                give={factory.give}
                error={error}
                onGive={(to, project, text) => run(() => api.manage("works", { to, project, text }))}
              />
            </footer>
          </>
        )}
      </section>
      {removing && (
        <ConfirmDialog
          title={`Remove ${name}?`}
          yes="Remove"
          no="Keep"
          onConfirm={async () => {
            if ((await run(() => api.manage(`${own}/remove`))) !== undefined) openFactory();
          }}
          onClose={() => setRemoving(false)}
        >
          {agent === null ? "The works that follow it go on." : "The works it has go on. It leaves the workflows it takes part in."}
        </ConfirmDialog>
      )}
    </div>
  );
}

/** What the factory is, while nobody is there. */
function Welcome({ onTeam, onAgent }: { onTeam: () => Promise<unknown>; onAgent: () => Promise<unknown> }) {
  return (
    <div className="factory__welcome">
      <p>
        Agents work here on their own: you give them work, or they wake up at a set time or at each commit. Your files do not
        change until you accept.
      </p>
      <p>
        <Button kind="primary" onPress={onTeam}>
          <Icon name="agent" />
          Start with a ready team
        </Button>
        <Button kind="plain" onPress={onAgent}>
          <Icon name="plus" />
          Make your own agent
        </Button>
      </p>
    </div>
  );
}

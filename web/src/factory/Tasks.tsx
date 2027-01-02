import { useRef, useState } from "react";
import * as api from "../api/client";
import type { Card, Factory, Line, Pile, RowAct } from "../api/factory-types";
import { openFactory } from "../app/useAddress";
import { Acts } from "../ui/Acts";
import { Button } from "../ui/Button";
import { Choice } from "../ui/Choice";
import { ConfirmDialog } from "../ui/ConfirmDialog";
import { Icon } from "../ui/Icon";
import { Board } from "./Board";
import { Columns } from "./Columns";
import { GiveLine } from "./GiveLine";
import { GiveMenu } from "./GiveMenu";
import { actOnWork, openLine } from "./rowActs";
import { TakersMenu } from "./TakersMenu";
import type { FactoryState } from "./useFactory";

/** Props for {@link Tasks}. */
export interface TasksProps {
  factory: Factory;
  error: string;
  run: FactoryState["run"];
  /** Whether the tasks are in columns, and how to change it. */
  columns: boolean;
  turn: () => void;
  /** Shows one project in the columns, "" for all. */
  onProject: (key: string) => void;
  onTeam: () => Promise<unknown>;
  onAgent: () => Promise<unknown>;
}

/** The main screen of the factory: the tasks, in a list or in columns. */
export function Tasks({ factory, error, run, columns, turn, onProject, onTeam, onAgent }: TasksProps) {
  const columnButton = useRef<HTMLSpanElement>(null);
  const [giveMenu, setGiveMenu] = useState<{ line: Line; from: Element } | null>(null);
  const [takersMenu, setTakersMenu] = useState<{ pile: Pile | null; from: Element } | null>(null);
  const [removingLine, setRemovingLine] = useState<Line | null>(null);
  const onAct = (act: RowAct, line: Line, from: Element): void => {
    if (act === "give") setGiveMenu({ line, from });
    else if (act === "edit") openFactory(`task/${line.task}`);
    else if (act === "drop") setRemovingLine(line);
    else void run(() => actOnWork(act, line.id));
  };
  const onTick = (line: Line): void => {
    void run(() => api.manage(`tasks/${line.task}/done`, { on: !line.done }));
  };
  const onDrop = (card: Card, pile: Pile, from: Element): void => {
    if (pile.asks) setGiveMenu({ line: card, from });
    else void run(() => api.manage(`tasks/${card.task}/drop`, { column: pile.key }));
  };
  /** What is done goes out of sight where one looks: the project shown, else all of them. */
  const onClear = (): void => {
    const project = factory.kanban?.projects.find((pick) => pick.on)?.value ?? "";
    void run(() => api.manage("tasks/clear", { project }));
  };
  const onTakers = (pile: Pile | null, from: Element): void => setTakersMenu({ pile, from });
  return (
    <>
      <header className="factory__head">
        <h2 className="factory__name">Tasks</h2>
        <span className="factory__status">{factory.status}</span>
        {columns && factory.kanban !== null && (
          <span className="give">
            <Choice
              label="Project shown"
              picks={factory.kanban.projects}
              onPick={async (key) => onProject(key)}
            />
          </span>
        )}
        {factory.kanban !== null && (
          <span ref={columnButton}>
            <Button kind="quiet" title="Add a column" onPress={() => void (columnButton.current && onTakers(null, columnButton.current))}>
              <Icon name="plus" />
              Column
            </Button>
          </span>
        )}
        <span className="views">
          <Acts
            acts={[
              { icon: "tasks", label: "List", on: !columns, onPress: () => columns && turn() },
              { icon: "columns", label: "Columns", on: columns, onPress: () => !columns && turn() },
            ]}
          />
        </span>
        <span className="give">
          <Choice label="Works at once" picks={factory.at_once} onPick={(works) => run(() => api.manage("at-once", { works: Number(works) }))} />
        </span>
        {!factory.blank && (
          <Button
            kind={factory.halted ? "primary" : "plain"}
            onPress={() => run(() => api.manage("halt", { on: !factory.halted }))}
          >
            <Icon name={factory.halted ? "play" : "pause"} />
            {factory.halted ? "Resume" : "Pause all"}
          </Button>
        )}
      </header>
      {/* Above the tasks: it is where one looks to add one. */}
      <div className="factory__new">
        <GiveLine
          title="New task"
          give={factory.give}
          error={error}
          quiet={factory.halted}
          onGive={(to, project, text) => run(() => api.manage("tasks", { to, project, text }))}
        />
      </div>
      <main className={columns ? "factory__body factory__body--columns" : "factory__body"}>
        {factory.blank && <Welcome onTeam={onTeam} onAgent={onAgent} />}
        {factory.kanban !== null ? (
          <Columns columns={factory.kanban.columns} onDrop={onDrop} onTakers={onTakers} onClear={onClear} onOpen={openLine} onAct={onAct} onTick={onTick} />
        ) : (
          <>
            {factory.board.every((shelf) => shelf.key === "done") && !factory.blank && (
              <p className="factory__hint">Nothing to do for now. The tasks you add show here, by project.</p>
            )}
            <Board shelves={factory.board} onClear={onClear} onOpen={openLine} onAct={onAct} onTick={onTick} />
          </>
        )}
      </main>
      {giveMenu && (
        <GiveMenu
          to={factory.give.to}
          from={giveMenu.from}
          onGive={(to) => {
            const line = giveMenu.line;
            setGiveMenu(null);
            void run(() => api.manage(`tasks/${line.task}/give`, { to }));
          }}
          onClose={() => setGiveMenu(null)}
        />
      )}
      {takersMenu && (
        <TakersMenu
          to={factory.give.to}
          pile={takersMenu.pile}
          from={takersMenu.from}
          onSave={(ids) => {
            const pile = takersMenu.pile;
            setTakersMenu(null);
            void run(() => api.manage(pile ? `columns/${pile.key}` : "columns", { takers: ids }));
          }}
          onRemove={() => {
            const pile = takersMenu.pile;
            setTakersMenu(null);
            if (pile) void run(() => api.manage(`columns/${pile.key}/remove`));
          }}
          onClose={() => setTakersMenu(null)}
        />
      )}
      {removingLine && (
        <ConfirmDialog
          title="Remove this task?"
          yes="Remove"
          no="Keep"
          onConfirm={async () => {
            await run(() => api.manage(`tasks/${removingLine.task}/remove`));
          }}
          onClose={() => setRemovingLine(null)}
        >
          Its words are lost. The work it was given to goes on.
        </ConfirmDialog>
      )}
    </>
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

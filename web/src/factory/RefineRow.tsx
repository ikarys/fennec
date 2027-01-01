import { useEffect, useRef, useState } from "react";
import type { Refined, TaskChange } from "../api/factory-types";
import { useAttempt } from "../app/useAttempt";
import { QuestionField } from "../questions/QuestionField";
import "../questions/QuestionsCard.css";
import { Button } from "../ui/Button";
import { Icon } from "../ui/Icon";

/** Props for {@link RefineRow}. */
export interface RefineRowProps {
  /** Has the task made ready for an agent. Changes nothing. */
  onRefine: (wish: string, signal: AbortSignal) => Promise<Refined>;
  /** Keeps what is proposed. Gives `undefined` when it was refused. */
  onKeep: (change: TaskChange) => Promise<unknown>;
}

/** Has a task made ready for an agent without starting it: what is proposed shows here, and only replaces it once the user keeps it. */
export function RefineRow({ onRefine, onKeep }: RefineRowProps) {
  const [wish, setWish] = useState("");
  const [refined, setRefined] = useState<Refined | null>(null);
  const [answers, setAnswers] = useState<Record<string, string>>({});
  const [asking, setAsking] = useState<AbortController | null>(null);
  const { error, attempt } = useAttempt();
  const last = useRef<AbortController>(undefined);
  // Nobody reads it once the page is left: the model stops too.
  useEffect(() => () => last.current?.abort(), []);

  const show = (next: Refined | null): void => {
    setRefined(next);
    setAnswers({});
  };
  const refine = async (): Promise<void> => {
    if (asking !== null) return;
    const turn = new AbortController();
    last.current = turn;
    setAsking(turn);
    await attempt(async () => {
      try {
        show(await onRefine(wish, turn.signal));
      } catch (problem) {
        // Stopped by the user: it is not a failure.
        if (!turn.signal.aborted) throw problem;
      }
    });
    setAsking(null);
  };
  const keep = async (): Promise<void> => {
    if (refined === null) return;
    const settled = refined.questions.map(({ q }) => ({ q, answer: answers[q] ?? "" }));
    if ((await onKeep({ title: refined.title, note: refined.note, settled })) === undefined) return;
    show(null);
    setWish("");
  };
  return (
    <>
      <div className="sheet__row">
        <b>Refine</b>
        <input
          className="field sheet__wish"
          type="text"
          autoComplete="off"
          aria-label="What matters in it"
          placeholder="Optional: what matters, what to leave out, in English…"
          value={wish}
          onChange={(event) => setWish(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.nativeEvent.isComposing) void refine();
          }}
        />
        {asking === null ? (
          <Button
            key="refine"
            kind="plain"
            title="A model reads the project and writes what an agent needs: where to look, when it is finished. The task does not start, and you choose what you keep. Settings, under Agents, says which model"
            onPress={() => void refine()}
          >
            <Icon name="wand" />
            {refined === null ? "Refine" : "Refine again"}
          </Button>
        ) : (
          <>
            <span role="status">Reading the project…</span>
            <Button key="stop" kind="danger" onPress={() => asking.abort()}>
              <Icon name="stop" />
              Stop
            </Button>
          </>
        )}
      </div>
      {error !== "" && (
        <p className="composer__error" role="alert">
          {error}
        </p>
      )}
      {refined !== null && (
        <section className="sheet__refined" aria-label="Proposed task">
          {refined.remark !== "" && (
            <p className="sheet__remark">
              <Icon name="warning" />
              {refined.remark}
            </p>
          )}
          <strong>{refined.title}</strong>
          {refined.note !== "" && <p>{refined.note}</p>}
          {refined.questions.map((question) => (
            <QuestionField
              key={question.q}
              question={question}
              answer={answers[question.q] ?? ""}
              onAnswer={(text) => setAnswers((before) => ({ ...before, [question.q]: text }))}
              keys={false}
            />
          ))}
          <div className="sheet__acts">
            <Button
              kind="primary"
              disabled={asking !== null}
              title="It replaces the title and the note. Your answers go with it; a question without one is left out"
              onPress={keep}
            >
              <Icon name="check" />
              Use it
            </Button>
            <Button kind="plain" onPress={() => show(null)}>
              Discard
            </Button>
          </div>
        </section>
      )}
    </>
  );
}

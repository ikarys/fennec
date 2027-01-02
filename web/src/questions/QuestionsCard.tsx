import { useRef, useState } from "react";
import type { FormEvent } from "react";
import type { Question } from "../api/types";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { Icon } from "../ui/Icon";
import { useFileAddress } from "../ui/Markdown";
import { Picture } from "../ui/Picture";
import { QuestionField } from "./QuestionField";
import "./QuestionsCard.css";

/** Props for {@link QuestionsCard}. */
export interface QuestionsCardProps {
  questions: Question[];
  /** One answer per question, in their order. */
  onSubmit: (answers: string[]) => Promise<unknown>;
  /** Not now. Without it, there is nothing to cancel. */
  onCancel?: () => Promise<unknown>;
}

/** What only the user can settle, with ready answers and what each one gives or costs. */
export function QuestionsCard({ questions, onSubmit, onCancel }: QuestionsCardProps) {
  const [answers, setAnswers] = useState(() => questions.map(() => ""));
  const address = useFileAddress();
  const form = useRef<HTMLFormElement>(null);
  const ready = answers.every((answer) => answer.trim() !== "");
  const answer = (at: number, text: string): void => setAnswers(answers.map((old, n) => (n === at ? text : old)));
  /** Questions left with an answer that the agent advises. */
  const advised = questions.filter(({ options }, at) => options.length > 0 && answers[at]?.trim() === "").length;
  /** Only picks: what goes is still read, and sent by the user. */
  const advise = (): void => {
    setAnswers(answers.map((old, at) => (old.trim() === "" ? (questions[at]?.options[0]?.label ?? "") : old)));
    // Its button goes: from the first answer, Enter submits.
    form.current?.querySelector("input")?.focus();
  };
  const submit = async (): Promise<void> => {
    if (ready) await onSubmit(answers.map((text) => text.trim()));
  };
  const enter = (event: FormEvent): void => {
    event.preventDefault();
    void submit();
  };
  return (
    <form ref={form} onSubmit={enter}>
      {questions.map(
        ({ picture, tag, q }) => picture !== "" && <Picture key={q} url={address(picture)} caption={tag || q} />,
      )}
      <Card
        icon="question"
        title="Questions"
        calls
        footer={
          <>
            <Button kind="primary" hot="↵" disabled={!ready} onPress={submit}>
              <Icon name="check" />
              Submit
            </Button>
            {/* One question: its first answer is one press away already. */}
            {questions.length > 1 && advised > 0 && (
              <Button kind="plain" hot="y" title="For the questions you left" onPress={advise}>
                <Icon name="proof" />
                Pick the advised
              </Button>
            )}
            {onCancel !== undefined && (
              <Button kind="danger" hot="x" arm onPress={onCancel}>
                <Icon name="close" />
                Cancel
              </Button>
            )}
          </>
        }
      >
        {questions.map((question, at) => (
          <QuestionField
            key={question.q}
            question={question}
            answer={answers[at] ?? ""}
            onAnswer={(text) => answer(at, text)}
            // One question: its answers are one key away.
            keys={questions.length === 1}
          />
        ))}
      </Card>
      {/* Enter in a field sends the form only when it holds a submit button. */}
      <input type="submit" hidden />
    </form>
  );
}

import { useState } from "react";
import type { FormEvent } from "react";
import type { Question } from "../api/types";
import { Button } from "../ui/Button";
import { Card } from "../ui/Card";
import { Icon } from "../ui/Icon";
import { Picture } from "../ui/Picture";
import { QuestionField } from "./QuestionField";
import "./QuestionsCard.css";

/** Props for {@link QuestionsCard}. */
export interface QuestionsCardProps {
  questions: Question[];
  /** Address of the pictures the questions speak of. */
  filesUrl: string;
  /** One answer per question, in their order. */
  onSubmit: (answers: string[]) => Promise<unknown>;
  /** Not now. Without it, there is nothing to cancel. */
  onCancel?: () => Promise<unknown>;
}

/** What only the user can settle, with ready answers and what each one gives or costs. */
export function QuestionsCard({ questions, filesUrl, onSubmit, onCancel }: QuestionsCardProps) {
  const [answers, setAnswers] = useState(() => questions.map(() => ""));
  const ready = answers.every((answer) => answer.trim() !== "");
  const answer = (at: number, text: string): void => setAnswers(answers.map((old, n) => (n === at ? text : old)));
  const submit = async (): Promise<void> => {
    if (ready) await onSubmit(answers.map((text) => text.trim()));
  };
  const enter = (event: FormEvent): void => {
    event.preventDefault();
    void submit();
  };
  return (
    <form onSubmit={enter}>
      {questions.map(
        ({ picture, tag, q }) => picture !== "" && <Picture key={q} url={filesUrl + picture} caption={tag || q} />,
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
            filesUrl={filesUrl}
          />
        ))}
      </Card>
      {/* Enter in a field sends the form only when it holds a submit button. */}
      <input type="submit" hidden />
    </form>
  );
}

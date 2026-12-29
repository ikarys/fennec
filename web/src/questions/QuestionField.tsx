import { useId, useState } from "react";
import type { Question } from "../api/types";

/** Props for {@link QuestionField}. */
export interface QuestionFieldProps {
  question: Question;
  answer: string;
  onAnswer: (text: string) => void;
  /** Each ready answer shows the key that picks it. */
  keys: boolean;
}

/** One question: ready answers to pick from, the advised one first, or words of one's own. */
export function QuestionField({ question: { tag, q, why, options }, answer, onAnswer, keys }: QuestionFieldProps) {
  const id = useId();
  const [other, setOther] = useState(false);
  const write = (
    <input
      type="text"
      className="question__own"
      aria-label={options.length > 0 ? "Your own answer" : q}
      autoFocus={other}
      value={answer}
      onChange={(event) => onAnswer(event.target.value)}
    />
  );
  return (
    <fieldset className="question" aria-describedby={why === "" ? undefined : id}>
      {tag !== "" && <span className="question__tag">{tag}</span>}
      <legend className="question__text">{q}</legend>
      {why !== "" && (
        <p id={id} className="question__why">
          {why}
        </p>
      )}
      {options.length === 0 && write}
      {options.length > 0 && (
        <div className="question__options">
          {options.map((option, at) => (
            <Option
              key={option.label}
              group={id}
              label={option.label}
              note={at === 0 ? "advised" : ""}
              why={option.why}
              hot={keys ? String(at + 1) : undefined}
              picked={!other && answer === option.label}
              onPick={() => {
                setOther(false);
                onAnswer(option.label);
              }}
            />
          ))}
          <Option
            group={id}
            label="Other"
            note=""
            why=""
            hot={keys ? String(options.length + 1) : undefined}
            picked={other}
            onPick={() => {
              setOther(true);
              onAnswer("");
            }}
          />
        </div>
      )}
      {other && write}
    </fieldset>
  );
}

interface OptionProps {
  group: string;
  label: string;
  note: string;
  why: string;
  hot?: string;
  picked: boolean;
  onPick: () => void;
}

/** A ready answer. */
function Option({ group, label, note, why, hot, picked, onPick }: OptionProps) {
  return (
    <label className="option">
      <input type="radio" name={group} checked={picked} onChange={onPick} data-hot={hot} />
      <span className="option__text">
        <span className="option__label">{label}</span>
        {note !== "" && <span className="option__note"> ({note})</span>}
        {why !== "" && <span className="option__why">{why}</span>}
      </span>
      {hot !== undefined && <kbd aria-hidden="true">{hot}</kbd>}
    </label>
  );
}

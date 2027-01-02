import { useId, useState } from "react";
import type { Question } from "../api/types";
import { useFileAddress } from "../ui/Markdown";
import { Viewer } from "../ui/Viewer";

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
  const address = useFileAddress();
  const [other, setOther] = useState(false);
  const tiled = options.some((option) => Boolean(option.picture));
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
        <div className={tiled ? "question__options question__options--tiles" : "question__options"}>
          {options.map((option, at) => (
            <Option
              key={option.label}
              group={id}
              label={option.label}
              note={at === 0 ? "advised" : ""}
              why={option.why}
              hot={keys ? String(at + 1) : undefined}
              picked={!other && answer === option.label}
              tile={tiled}
              picture={option.picture ? address(option.picture) : undefined}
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
            tile={tiled}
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

/** Props for {@link Option}. */
interface OptionProps {
  group: string;
  label: string;
  note: string;
  why: string;
  hot?: string;
  picked: boolean;
  tile: boolean;
  picture?: string;
  onPick: () => void;
}

/** A ready answer. */
function Option({ group, label, note, why, hot, picked, tile, picture, onPick }: OptionProps) {
  const [enlarged, setEnlarged] = useState(false);
  const [lost, setLost] = useState(false);
  const text = (
    <span className="option__text">
      <span className="option__label">{label}</span>
      {note !== "" && <span className="option__note"> ({note})</span>}
      {why !== "" && <span className="option__why">{why}</span>}
    </span>
  );
  if (!tile) {
    return (
      <label className="option">
        <input type="radio" name={group} checked={picked} onChange={onPick} data-hot={hot} />
        {text}
        {hot !== undefined && <kbd aria-hidden="true">{hot}</kbd>}
      </label>
    );
  }
  return (
    <div className={picture ? "tile" : "tile tile--wide"}>
      <label className={picture ? "option option--tile" : "option"}>
        {/* The label names the answer already: said twice, a screen reader would repeat it. */}
        {picture && !lost && <img className="option__sketch" src={picture} alt="" onError={() => setLost(true)} />}
        {picture && lost && <span className="option__lost">This picture cannot be shown</span>}
        <input type="radio" name={group} checked={picked} onChange={onPick} data-hot={hot} />
        {text}
        {hot !== undefined && <kbd aria-hidden="true">{hot}</kbd>}
      </label>
      {picture && !lost && (
        <button className="option__enlarge" type="button" aria-label={`Enlarge ${label}`} onClick={() => setEnlarged(true)}>
          Enlarge
        </button>
      )}
      {picture && enlarged && <Viewer url={picture} caption={label} onClose={() => setEnlarged(false)} />}
    </div>
  );
}

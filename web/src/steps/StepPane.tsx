import type { Detail } from "../api/step-types";
import { Button } from "../ui/Button";
import { DiffLines } from "../ui/DiffLines";
import { Picture } from "../ui/Picture";
import { useCopied } from "../ui/useCopied";
import { useFollow } from "../ui/useFollow";
import "./StepPane.css";

/** Props for {@link StepPane}. */
export type StepPaneProps = Omit<Detail, "title"> & Partial<Pick<Detail, "title">>;

/** What a step showed, in its own frame. What a command printed is read from its end. */
export function StepPane({ title = "", form, text, picture }: StepPaneProps) {
  const [copied, markCopied] = useCopied();
  const { view, onScroll } = useFollow<HTMLDivElement>(form === "output");
  const copy = async (): Promise<void> => {
    await navigator.clipboard.writeText(text || title);
    markCopied();
  };
  return (
    <div className="pane">
      {title !== "" && (
        <div className="pane__head">
          <span>{title}</span>
          <Button kind="quiet" onPress={copy}>
            {copied ? "Copied" : "Copy"}
          </Button>
        </div>
      )}
      <div ref={view} className="pane__scroll" onScroll={onScroll}>
        {picture && <Picture url={`data:${picture.mime};base64,${picture.data}`} caption="" />}
        {text !== "" && (form === "diff" ? <DiffLines text={text} /> : <pre className={`pane__text pane__text--${form}`}>{text}</pre>)}
        {text === "" && !picture && <p className="pane__text pane__text--thought">It showed nothing.</p>}
      </div>
    </div>
  );
}

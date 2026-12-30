import { useEffect, useId, useRef, useState } from "react";
import { Line } from "../composer/Line";
import { Button } from "../ui/Button";
import "./EditField.css";

/** Props for {@link EditField}. */
export interface EditFieldProps {
  /** The words to start from. */
  text: string;
  /** What sending costs, "" for nothing. */
  warning: string;
  /** Asks this instead; resolves to whether it went. */
  onSend: (text: string) => Promise<boolean>;
  onClose: () => void;
}

/** A request being written again, in its place. */
export function EditField({ text: before, warning, onSend, onClose }: EditFieldProps) {
  const [text, setText] = useState(before);
  const sending = useRef(false);
  const field = useRef<HTMLTextAreaElement>(null);
  const id = useId();
  useEffect(() => {
    field.current?.focus();
    field.current?.setSelectionRange(before.length, before.length);
  }, [before]);

  const send = async (): Promise<void> => {
    if (text.trim() === "" || sending.current) return;
    sending.current = true;
    const sent = await onSend(text.trim());
    sending.current = false;
    if (sent) onClose();
  };
  return (
    <div className="edit">
      <Line
        id={id}
        ref={field}
        label="Edit the request"
        placeholder="Say what you want"
        text={text}
        onText={setText}
        onSend={() => void send()}
        onKey={(event) => {
          if (event.key !== "Escape") return;
          // It closes this field, and nothing else on the page.
          event.stopPropagation();
          onClose();
        }}
      />
      <div className="edit__bar">
        {warning !== "" && <p className="edit__warning">{warning}</p>}
        <Button kind="quiet" onPress={onClose}>
          Cancel
        </Button>
        <Button kind="primary" onPress={send} disabled={text.trim() === ""}>
          Send
        </Button>
      </div>
    </div>
  );
}

import { useContext, useEffect, useId, useRef, useState } from "react";
import type { Handed } from "../api/types";
import { Line } from "../composer/Line";
import { HandedFiles } from "../files/HandedFiles";
import { Button } from "../ui/Button";
import { FilesContext } from "../ui/Markdown";
import "./EditField.css";

/** Props for {@link EditField}. */
export interface EditFieldProps {
  /** The words to start from. */
  text: string;
  /** The files that go with them. */
  files: Handed[];
  /** What sending costs, "" for nothing. */
  warning: string;
  /** Asks this instead; resolves to whether it went. */
  onSend: (text: string, files: string[]) => Promise<boolean>;
  onClose: () => void;
}

/** A request being written again, in its place. */
export function EditField({ text: before, files: given, warning, onSend, onClose }: EditFieldProps) {
  const [text, setText] = useState(before);
  const [files, setFiles] = useState(given);
  const url = useContext(FilesContext)?.url ?? "";
  const nothing = text.trim() === "" && files.length === 0;
  const sending = useRef(false);
  const field = useRef<HTMLTextAreaElement>(null);
  const id = useId();
  useEffect(() => {
    field.current?.focus();
    field.current?.setSelectionRange(before.length, before.length);
  }, [before]);

  const send = async (): Promise<void> => {
    if (nothing || sending.current) return;
    sending.current = true;
    const sent = await onSend(text.trim(), files.map((file) => file.path));
    sending.current = false;
    if (sent) onClose();
  };
  return (
    <div className="edit">
      <HandedFiles files={files} url={url} onRemove={(path) => setFiles(files.filter((file) => file.path !== path))} />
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
        <Button kind="primary" onPress={send} disabled={nothing}>
          Send
        </Button>
      </div>
    </div>
  );
}

import { useEffect, useId, useRef } from "react";
import type { ReactNode } from "react";
import "./Dialog.css";

/** Props for {@link Dialog}. */
export interface DialogProps {
  title: string;
  /** Asked by Escape. The owner takes the dialog away. */
  onClose: () => void;
  /** It takes the whole window. */
  wide?: boolean;
  children: ReactNode;
}

/** A window above the page, open as long as it is mounted. */
export function Dialog({ title, onClose, wide = false, children }: DialogProps) {
  const box = useRef<HTMLDialogElement>(null);
  const heading = useId();
  useEffect(() => {
    const dialog = box.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);
  const cancel = (event: { preventDefault: () => void }): void => {
    event.preventDefault();
    onClose();
  };
  return (
    <dialog ref={box} className={wide ? "dialog dialog--wide" : "dialog"} aria-labelledby={heading} onCancel={cancel}>
      <h2 id={heading} className="dialog__title">
        {title}
      </h2>
      {children}
    </dialog>
  );
}

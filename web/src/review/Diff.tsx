import { useEffect, useState } from "react";
import { getDiff } from "../api/client";
import { DiffLines } from "../ui/DiffLines";
import { reason } from "../ui/text";

/** Props for {@link Diff}. */
export interface DiffProps {
  /** The conversation. */
  id: string;
  path: string;
  /** Changes with the files: the difference is read again. */
  version: number;
}

/** What changed in a file. */
export function Diff({ id, path, version }: DiffProps) {
  const [text, setText] = useState<string | null>(null);
  useEffect(() => {
    let shown = true;
    const show = (read: string): void => {
      if (shown) setText(read);
    };
    getDiff(id, path).then(show, (error: unknown) => show(reason(error)));
    return () => {
      shown = false;
    };
  }, [id, path, version]);
  return text && <DiffLines text={text} />;
}

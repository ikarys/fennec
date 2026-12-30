import { useEffect, useState } from "react";
import { getText } from "../api/client";
import type { Passage } from "../api/types";
import { Markdown } from "../ui/Markdown";
import { reason } from "../ui/text";

/** Props for {@link TextPage}. */
export interface TextPageProps {
  /** The conversation. */
  id: string;
  path: string;
  /** Changes with the file: it is read again. */
  version: string;
}

/** How each passage is said by a screen reader. */
const SAID = { same: undefined, new: "New", gone: "Taken away" };

/** A Markdown file as it reads, with what changed in it. */
export function TextPage({ id, path, version }: TextPageProps) {
  const [passages, setPassages] = useState<Passage[]>([]);
  useEffect(() => {
    let shown = true;
    const show = (read: Passage[]): void => {
      if (shown) setPassages(read);
    };
    getText(id, path).then(show, (error: unknown) => show([{ mark: "same", text: reason(error) }]));
    return () => {
      shown = false;
    };
  }, [id, path, version]);
  return (
    <article className="preview__text">
      {passages.map((passage, at) => (
        <div key={at} className={`passage passage--${passage.mark}`} aria-label={SAID[passage.mark]}>
          <Markdown text={passage.text} />
        </div>
      ))}
    </article>
  );
}

import { useState } from "react";
import type { MouseEvent } from "react";
import { Viewer } from "./Viewer";
import "./Picture.css";

/** Props for {@link Picture}. */
export interface PictureProps {
  url: string;
  /** What it shows, written under it. */
  caption: string;
}

/** A framed picture of the conversation. One that cannot be read says so. */
export function Picture({ url, caption }: PictureProps) {
  const [lost, setLost] = useState(false);
  const [large, setLarge] = useState(false);
  const enlarge = (event: MouseEvent): void => {
    // It stays a link: Ctrl and the middle button open a tab, as everywhere.
    if (event.ctrlKey || event.metaKey || event.shiftKey) return;
    event.preventDefault();
    setLarge(true);
  };
  // Spans: Markdown puts pictures inside paragraphs, which hold no block.
  return (
    <span className="picture" role="figure" aria-label={caption}>
      {lost ? (
        <span className="picture__lost">This picture cannot be shown: its file is missing or cannot be read.</span>
      ) : (
        <a href={url} target="_blank" rel="noopener noreferrer" title="Enlarge" onClick={enlarge}>
          <img src={url} alt={caption} onError={() => setLost(true)} />
        </a>
      )}
      {large && <Viewer url={url} caption={caption} onClose={() => setLarge(false)} />}
      {caption !== "" && <span className="picture__caption">{caption}</span>}
    </span>
  );
}

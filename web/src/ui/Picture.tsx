import { useState } from "react";
import "./Picture.css";

/** Props for {@link Picture}. */
export interface PictureProps {
  url: string;
  /** What it shows, written under it. */
  caption: string;
}

/** A framed picture of the conversation. One that cannot be read leaves its caption alone. */
export function Picture({ url, caption }: PictureProps) {
  const [lost, setLost] = useState(false);
  // Spans: Markdown puts pictures inside paragraphs, which hold no block.
  return (
    <span className="picture" role="figure" aria-label={caption}>
      {!lost && (
        <a href={url} target="_blank" rel="noopener noreferrer" title="Open at full size">
          <img src={url} alt={caption} onError={() => setLost(true)} />
        </a>
      )}
      {caption !== "" && <span className="picture__caption">{caption}</span>}
    </span>
  );
}

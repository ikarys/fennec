import { useState } from "react";
import { createPortal } from "react-dom";
import { Button } from "./Button";
import { Dialog } from "./Dialog";
import { Icon } from "./Icon";
import "./Viewer.css";

/** Props for {@link Viewer}. */
export interface ViewerProps {
  url: string;
  caption: string;
  /** Another picture to compare it with, on its left. */
  beside?: { url: string; caption: string };
  onClose: () => void;
}

/** A picture over the whole window: fitted to it, or at its real size. */
export function Viewer({ url, caption, beside, onClose }: ViewerProps) {
  const [real, setReal] = useState(false);
  const zoom = real ? "Fit to the window" : "Real size";
  // Out of the text it is opened from: a paragraph holds no window.
  return createPortal(
    <Dialog wide title={caption || "Picture"} onClose={onClose}>
      <div className="viewer__tools">
        <Button kind="quiet" onPress={() => setReal(!real)}>
          {zoom}
        </Button>
        <a className="button button--icon" href={url} target="_blank" rel="noopener noreferrer" title="Open in the browser" aria-label="Open in the browser">
          <Icon name="open" />
        </a>
        <Button kind="icon" title="Close" onPress={onClose}>
          <Icon name="close" />
        </Button>
      </div>
      <div className={["viewer", real && "viewer--real", beside && "viewer--two"].filter(Boolean).join(" ")}>
        {beside && <img src={beside.url} alt={beside.caption} title={beside.caption} onClick={() => setReal(!real)} />}
        {/* The mouse has the picture itself, the keyboard has the button. */}
        <img src={url} alt={caption} title={zoom} onClick={() => setReal(!real)} />
      </div>
    </Dialog>,
    document.body,
  );
}

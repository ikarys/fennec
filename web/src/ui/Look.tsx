import { useContext, useState } from "react";
import type { Sight } from "../api/types";
import { Button } from "./Button";
import { Icon } from "./Icon";
import { FilesContext, useFileAddress } from "./Markdown";
import { Viewer } from "./Viewer";
import "./Look.css";

/** Props for {@link Look}. */
export interface LookProps {
  sight: Sight;
  /** What it is called. */
  title: string;
  /** It has the room to be seen as it is. */
  large?: boolean;
  /** The picture it was made from, to compare with. */
  from?: Sight | null;
}

/** What somebody made: a picture is seen and opens over the page, anything else is read beside the session. */
export function Look({ sight: { path, picture }, title, large = false, from = null }: LookProps) {
  const files = useContext(FilesContext);
  const address = useFileAddress();
  const [open, setOpen] = useState(false);
  const [lost, setLost] = useState(false);
  if (files === null) return null;
  if (!picture || lost) {
    return (
      <Button kind={large ? "quiet" : "icon"} title={`Read ${path}`} onPress={() => files.show(path)}>
        <Icon name="page" />
        {large && "Read it"}
      </Button>
    );
  }
  return (
    <>
      <button type="button" className={large ? "look look--large" : "look"} title={`Enlarge ${title}`} aria-label={`Enlarge ${title}`} onClick={() => setOpen(true)}>
        <img src={address(path)} alt="" loading="lazy" onError={() => setLost(true)} />
      </button>
      {open && (
        <Viewer
          url={address(path)}
          caption={title}
          beside={from === null || from.path === path ? undefined : { url: address(from.path), caption: "Reference" }}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  );
}

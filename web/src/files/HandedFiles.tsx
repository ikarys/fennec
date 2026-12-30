import { useState } from "react";
import type { Handed } from "../api/types";
import { Icon } from "../ui/Icon";
import { Viewer } from "../ui/Viewer";
import "./HandedFiles.css";

/** Props for {@link HandedFiles}. */
export interface HandedFilesProps {
  /** Files handed with a message. */
  files: Handed[];
  /** Address of the files of the conversation, ended by `/`. */
  url: string;
  /** Takes one back. Without it, they are only shown. */
  onRemove?: (path: string) => void;
}

/** The files handed with a message: a picture as itself, another file by its name. */
export function HandedFiles({ files, url, onRemove }: HandedFilesProps) {
  if (files.length === 0) return null;
  return (
    <ul className="handed" aria-label="Files handed over">
      {files.map((file) => (
        <One key={file.path} file={file} url={url} onRemove={onRemove} />
      ))}
    </ul>
  );
}

/** One of them. A picture that cannot be read is shown by its name too. */
function One({ file: { path, name, kind }, url, onRemove }: Omit<HandedFilesProps, "files"> & { file: Handed }) {
  const [lost, setLost] = useState(false);
  const [large, setLarge] = useState(false);
  return (
    <li className="handed__item">
      {kind === "picture" && !lost ? (
        <button type="button" className="handed__picture" title={`Enlarge ${name}`} aria-label={`Enlarge ${name}`} onClick={() => setLarge(true)}>
          <img className="handed__thumb" src={url + path} alt="" onError={() => setLost(true)} />
        </button>
      ) : (
        <span className={onRemove ? "handed__file handed__file--removable" : "handed__file"} title={name}>
          <Icon name={kind} />
          <span className="handed__name">{name}</span>
        </span>
      )}
      {onRemove && (
        <button type="button" className="handed__remove" title={`Remove ${name}`} aria-label={`Remove ${name}`} onClick={() => onRemove(path)}>
          <Icon name="close" />
        </button>
      )}
      {large && <Viewer url={url + path} caption={name} onClose={() => setLarge(false)} />}
    </li>
  );
}

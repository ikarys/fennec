import { useState } from "react";
import type { ReactNode } from "react";
import type { TreeNode } from "../api/types";
import { Icon } from "../ui/Icon";
import { leaves, selectedCount, toggle } from "./selection";
import type { Selection } from "./selection";
import "./FileTree.css";

/**
 * Props for {@link FileTree}.
 */
export interface FileTreeProps {
  /** Changed files and folders to show. */
  nodes: TreeNode[];
  /** Paths of files left out; everything else is selected. */
  out: Selection;
  /** Called with the new set of out paths when a checkbox changes. */
  onChange: (out: Selection) => void;
  /** Disables checkboxes; opening rows still works. */
  disabled?: boolean;
  /** Renders the detail shown under a file when its name button is pressed. */
  renderFile: (path: string) => ReactNode;
}

interface TreeItemProps {
  node: TreeNode;
  out: Selection;
  onChange: (out: Selection) => void;
  disabled?: boolean;
  renderFile: (path: string) => ReactNode;
}

const KIND_INFO = {
  added: { letter: "A", word: "Added", className: "file-tree__kind--added" },
  modified: {
    letter: "M",
    word: "Modified",
    className: "file-tree__kind--modified",
  },
  deleted: { letter: "D", word: "Deleted", className: "file-tree__kind--deleted" },
} as const;

/**
 * Shows changed files as a nested list with checkboxes for staging.
 */
export function FileTree({
  nodes,
  out,
  onChange,
  disabled,
  renderFile,
}: FileTreeProps) {
  return (
    <ul className="file-tree">
      {nodes.map((node) => (
        <TreeItem
          key={node.path}
          node={node}
          out={out}
          onChange={onChange}
          disabled={disabled}
          renderFile={renderFile}
        />
      ))}
    </ul>
  );
}

function TreeItem(props: TreeItemProps) {
  if (props.node.kind === null) {
    return <FolderItem {...props} />;
  }
  return <FileItem {...props} />;
}

function FolderItem({
  node,
  out,
  onChange,
  disabled = false,
  renderFile,
}: TreeItemProps) {
  const [open, setOpen] = useState(!node.folded);
  const total = leaves(node).length;
  const selected = selectedCount(node, out);
  const all = total > 0 && selected === total;
  const some = selected > 0 && selected < total;

  return (
    <li className="file-tree__item">
      <div className="file-tree__row file-tree__row--folder">
        <button
          type="button"
          className={
            open
              ? "file-tree__chevron file-tree__chevron--open"
              : "file-tree__chevron"
          }
          aria-expanded={open}
          aria-label={`Toggle ${node.name}`}
          onClick={() => setOpen((value) => !value)}
        >
          <Icon name="chevron" />
        </button>
        <input
          type="checkbox"
          className="file-tree__checkbox"
          aria-label={node.name}
          checked={all}
          ref={(element) => {
            if (element !== null) {
              element.indeterminate = some;
            }
          }}
          disabled={disabled}
          onChange={() => onChange(toggle(node, out))}
        />
        <span className="file-tree__name">{node.name}</span>
        <span className="file-tree__count">
          {`${selected}/${total}`}
        </span>
      </div>
      {open && node.children.length > 0 && (
        <ul className="file-tree__children">
          {node.children.map((child) => (
            <TreeItem
              key={child.path}
              node={child}
              out={out}
              onChange={onChange}
              disabled={disabled}
              renderFile={renderFile}
            />
          ))}
        </ul>
      )}
    </li>
  );
}

function FileItem({
  node,
  out,
  onChange,
  disabled = false,
  renderFile,
}: TreeItemProps) {
  const [open, setOpen] = useState(false);
  const info = node.kind === null ? undefined : KIND_INFO[node.kind];

  return (
    <li className="file-tree__item">
      <div className="file-tree__row file-tree__row--file">
        <span className="file-tree__spacer" aria-hidden="true" />
        <input
          type="checkbox"
          className="file-tree__checkbox"
          aria-label={node.path}
          checked={!out.has(node.path)}
          disabled={disabled}
          onChange={() => onChange(toggle(node, out))}
        />
        <button
          type="button"
          className="file-tree__name-button"
          aria-expanded={open}
          onClick={() => setOpen((value) => !value)}
        >
          <span className={node.seen === "read" ? "file-tree__name file-tree__name--read" : "file-tree__name"}>{node.name}</span>
        </button>
        {node.lost && (
          <span className="file-tree__lost" title="Nothing could give it back">
            Only copy
          </span>
        )}
        {node.seen === "changed" && <span className="file-tree__changed" title="Changed since you read it">New changes</span>}
        {info !== undefined && (
          <span className={`file-tree__kind ${info.className}`} title={info.word}>
            {info.letter}
          </span>
        )}
        <span className="file-tree__stats">
          {node.added > 0 && (
            <span className="file-tree__added">{`+${node.added}`}</span>
          )}
          {node.removed > 0 && (
            <span className="file-tree__removed">{`-${node.removed}`}</span>
          )}
        </span>
      </div>
      {open && <div className="file-tree__detail">{renderFile(node.path)}</div>}
    </li>
  );
}

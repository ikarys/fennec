import type { TreeNode } from "../api/types";

/**
 * Paths of files left out of the selection.
 * Everything not in the set is selected, so a file that appears later is selected too.
 */
export type Selection = ReadonlySet<string>;

/**
 * Returns the paths of every file under `node`, or `node` itself when it is a file.
 */
export function leaves(node: TreeNode): string[] {
  if (node.kind !== null) {
    return [node.path];
  }
  return node.children.flatMap((child) => leaves(child));
}

/**
 * Returns the paths of every file of a tree that is not in `out`.
 */
export function selected(tree: TreeNode[], out: Selection): string[] {
  return tree.flatMap(leaves).filter((path) => !out.has(path));
}

/**
 * Counts how many files under `node` are not in `out`.
 */
export function selectedCount(node: TreeNode, out: Selection): number {
  return leaves(node).filter((path) => !out.has(path)).length;
}

/**
 * Returns a new set with every file under `node` out when all were selected, or in when any was out.
 */
export function toggle(node: TreeNode, out: Selection): Selection {
  const paths = leaves(node);
  const next = new Set(out);
  if (paths.length > 0 && paths.every((path) => !out.has(path))) {
    for (const path of paths) {
      next.add(path);
    }
  } else {
    for (const path of paths) {
      next.delete(path);
    }
  }
  return next;
}

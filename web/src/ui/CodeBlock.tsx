import { createContext, isValidElement, useContext } from "react";
import type { ReactNode } from "react";
import { Button } from "./Button";
import { Icon } from "./Icon";
import "./CodeBlock.css";

/** Runs a block of commands in the terminal of the user. Without it, or while a block is being written, there is no button. */
export const RunContext = createContext<((text: string) => Promise<unknown>) | null>(null);

/** Blocks that are commands, for the shell of the terminal. */
const COMMANDS = /\blanguage-(bash|sh|shell|zsh|console|shellsession)\b/;

/** A block of code. Commands have a button that runs them. */
export function CodeBlock({ children }: { children?: ReactNode }) {
  const run = useContext(RunContext);
  const code = isValidElement<{ className?: string; children?: ReactNode }>(children) ? children.props : {};
  const text = typeof code.children === "string" ? code.children : "";
  const block = <pre>{children}</pre>;
  if (run === null || text.trim() === "" || !COMMANDS.test(code.className ?? "")) return block;
  return (
    <div className="codeblock">
      {block}
      <Button kind="icon" title="Run in the terminal" onPress={() => run(text)}>
        <Icon name="play" />
      </Button>
    </div>
  );
}

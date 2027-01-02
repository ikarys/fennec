/** Props for {@link CheckCommand}. */
export interface CheckCommandProps {
  command: string;
}

/** The command that proves a work, on one line: a long one opens, and never pushes the decision out of sight. */
export function CheckCommand({ command }: CheckCommandProps) {
  return (
    <details className="checked">
      <summary title="Whole command">
        <code>{command}</code>
      </summary>
    </details>
  );
}

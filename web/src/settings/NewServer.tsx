import { useState } from "react";
import type { SubmitEvent } from "react";
import "./NewServer.css";

/** Props for {@link NewServer}. */
export interface NewServerProps {
  /** Adds it. Gives whether it was accepted. */
  onAdd: (server: { name: string; at: string; header: string }) => Promise<boolean>;
}

/** Adds an MCP server, by its address or by the command that starts it. */
export function NewServer({ onAdd }: NewServerProps) {
  const [asking, setAsking] = useState(false);
  const add = async (event: SubmitEvent<HTMLFormElement>): Promise<void> => {
    event.preventDefault();
    const form = event.currentTarget;
    const typed = new FormData(form);
    const text = (name: string): string => String(typed.get(name));
    setAsking(true);
    const added = await onAdd({ name: text("name"), at: text("at"), header: text("header") });
    setAsking(false);
    // What was refused stays, to be corrected.
    if (added) form.reset();
  };
  return (
    <form className="new-server" aria-label="Add a server" onSubmit={(event) => void add(event)}>
      <input name="name" aria-label="Name" placeholder="Name" required autoComplete="off" />
      <input name="at" aria-label="Address or command" placeholder="https://box/mcp, or KEY=abc npx some-server" required autoComplete="off" />
      <input name="header" type="password" aria-label="Token or header" placeholder="Token, or Header: value" autoComplete="off" />
      <button type="submit" className="button button--plain" disabled={asking}>
        {asking ? "Asking it" : "Add"}
      </button>
    </form>
  );
}

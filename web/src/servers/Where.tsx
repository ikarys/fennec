import type { Server } from "../api/types";

/** Where a server answers, else where it stands, else what it runs. */
export function Where({ server: { address, note, tone, command } }: { server: Server }) {
  if (address !== "")
    return (
      <a href={address} target="_blank" rel="noopener noreferrer">
        {address.replace(/^https?:\/\/|\/$/g, "")}
      </a>
    );
  if (note !== "") return <span className={`tone--${tone}`}>{note}</span>;
  return <code title={command}>{command}</code>;
}

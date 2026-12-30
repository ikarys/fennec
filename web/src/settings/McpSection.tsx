import * as api from "../api/settings";
import type { McpEdit, McpServer } from "../api/settings-types";
import { Button } from "../ui/Button";
import { NewServer } from "./NewServer";
import { Tick, Ticks } from "./Ticks";
import { useSettings } from "./useSettings";
import "./McpSection.css";

/** The MCP servers: which ones there are, and which of their tools the agent has. */
export function McpSection() {
  const { value, error, change } = useSettings(api.getMcp);
  if (value === null) return <p>{error || "Reading the servers"}</p>;
  const { servers, found } = value;
  const edit = (what: McpEdit): Promise<boolean> => change(() => api.editMcp(what));
  return (
    <section aria-label="MCP">
      <p>
        Programs that lend their tools to the agent. Fennec calls them itself, outside of the sandbox: what a ticked tool does is real, and is not
        undone with the files. The ones that say they only read are ticked for you.
      </p>
      {error !== "" && (
        <p role="alert" className="tone--bad">
          {error}
        </p>
      )}
      <Ticks>
        {servers.map((server) => (
          <Server key={server.name} server={server} onEdit={edit} />
        ))}
      </Ticks>
      {found.length > 0 && (
        <div className="mcp__found">
          <Button kind="plain" onPress={() => edit({ do: "import" })}>
            Import from Claude Code
          </Button>
          <span>{found.join(", ")}</span>
        </div>
      )}
      <NewServer onAdd={(server) => edit({ do: "add", ...server })} />
      <p>A program can take a minute to answer the first time: it may have to be downloaded.</p>
    </section>
  );
}

/** One server, which opens on its tools. */
function Server({ server, onEdit }: { server: McpServer; onEdit: (edit: McpEdit) => Promise<boolean> }) {
  const { name, place, on, note, trouble, tools } = server;
  return (
    <Tick
      name={name}
      what={trouble === "" ? note : <span className="tone--bad">{trouble}</span>}
      on={on}
      label={`Lend the tools of ${name}`}
      onTick={() => void onEdit({ do: "turn", name, on: !on })}
      acts={[
        { icon: "reload", label: `Ask ${name} again what it can do`, onPress: () => void onEdit({ do: "look", name }) },
        { icon: "drop", label: `Remove ${name}`, removes: true, onPress: () => void onEdit({ do: "remove", name }) },
      ]}
    >
      <code>{place}</code>
      <Ticks>
        {tools.map((tool) => (
          <Tick
            key={tool.name}
            name={tool.name}
            what={
              <>
                {tool.acts && <em className="mcp__acts">can change things</em>} {tool.about}
              </>
            }
            on={tool.on}
            label={`Lend ${tool.name}`}
            onTick={() => void onEdit({ do: "tick", name, tool: tool.name, on: !tool.on })}
          />
        ))}
      </Ticks>
    </Tick>
  );
}

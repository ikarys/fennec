import { useEffect, useState } from "react";
import { leaveFor, spendLogin } from "../api/login";
import * as api from "../api/settings";
import type { McpEdit, McpServer, McpSettings } from "../api/settings-types";
import { Button } from "../ui/Button";
import { ServerForm } from "./ServerForm";
import type { ServerKind } from "./ServerForm";
import { Tick, Ticks } from "./Ticks";
import { useSettings } from "./useSettings";
import "./McpSection.css";

/** What an MCP server is set with. */
const KIND: ServerKind = {
  ways: ["nothing", "key", "headers", "login"],
  place: "Address or command",
  hint: "https://box/mcp, or KEY=abc npx some-server",
  named: true,
};

/** The MCP servers: which ones there are, and which of their tools the agent has. */
export function McpSection() {
  const { value, error, change } = useSettings(api.getMcp);
  const [ending, setEnding] = useState(false);
  useEffect(() => {
    const address = spendLogin();
    if (address === null) return;
    setEnding(true);
    void change(() => api.finishMcp(address)).finally(() => setEnding(false));
    // Only when the page comes back from a login.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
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
      {ending && <p role="status">Ending the login</p>}
      <Ticks>
        {servers.map((server) => (
          <Server key={server.name} server={server} onEdit={edit} onConnect={() => change(() => connect(server.name))} />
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
      <ServerForm label="Add a server" kind={KIND} onSave={(typed) => edit({ do: "add", ...typed })} />
      <p>A program can take a minute to answer the first time: it may have to be downloaded.</p>
    </section>
  );
}

/** Leaves for the login page of a server. The page is still there meanwhile, with what it showed. */
async function connect(name: string): Promise<McpSettings> {
  leaveFor(await api.connectMcp(name));
  return api.getMcp();
}

/** Props for {@link Server}. */
interface ServerProps {
  server: McpServer;
  onEdit: (edit: McpEdit) => Promise<boolean>;
  onConnect: () => Promise<unknown>;
}

/** One server, which opens on its tools. */
function Server({ server, onEdit, onConnect }: ServerProps) {
  const { name, place, on, note, trouble, tools, login } = server;
  const [editing, setEditing] = useState(false);
  if (editing) {
    return (
      <li>
        <ServerForm
          label={`Edit ${name}`}
          kind={KIND}
          server={{ name, ...server.form }}
          onSave={({ name: to, ...typed }) => onEdit({ do: "change", name, to, ...typed })}
          onClose={() => setEditing(false)}
        />
      </li>
    );
  }
  return (
    <Tick
      name={name}
      what={trouble === "" ? note : <span className="tone--bad">{trouble}</span>}
      on={on}
      label={`Lend the tools of ${name}`}
      onTick={() => void onEdit({ do: "turn", name, on: !on })}
      aside={
        <>
          {login === "needed" && (
            <Button kind="primary" onPress={onConnect} title={`Log in to ${name}`}>
              Connect
            </Button>
          )}
          {login === "done" && (
            <>
              <span className="mcp__in">Connected</span>
              <Button kind="quiet" onPress={() => onEdit({ do: "disconnect", name })} title={`Forget the login to ${name}`}>
                Disconnect
              </Button>
            </>
          )}
        </>
      }
      acts={[
        { icon: "edit", label: `Edit ${name}`, onPress: () => setEditing(true) },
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

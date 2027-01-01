//! MCP servers: tools of other programs that Fennec calls for the agent, outside of the sandbox.
//!
//! The agent asks and reads what comes back. It never sees where a server is, nor what opens it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Between the name of a server and the one of its tool. No tool of Fennec has it in its name.
const BETWEEN: &str = "__";
/// The header that says who asks.
pub const AUTHORIZATION: &str = "Authorization";
/// What comes before an API key in it.
pub const BEARER: &str = "Bearer ";
/// Longest name of a server.
const LONGEST: usize = 32;

/// A server, as the user set it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Server {
    /// What the user calls it. Unique.
    pub name: String,
    /// How it is reached.
    pub reach: Reach,
    /// Its tools are lent to the agent.
    pub on: bool,
    /// What it could do the last time it was asked.
    #[serde(default)]
    pub tools: Vec<Tool>,
    /// What the user said of a tool. The others are lent when they only read.
    #[serde(default)]
    pub ticks: BTreeMap<String, bool>,
    /// It is opened by a login, and this is what Fennec says it is there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<Client>,
    /// What the login of the user left. Only who speaks to the server reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass: Option<Value>,
}

/// What Fennec is for the login page of a server. Empty, it registers there by itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Client {
    /// The id the server knows it by.
    pub id: String,
    /// The secret that goes with this id.
    pub secret: String,
    /// What is asked for. Empty, the server says.
    pub scopes: Vec<String>,
}

/// Why a server cannot be used.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trouble {
    /// In words for the user.
    pub why: String,
    /// It wants to know who asks.
    pub login: bool,
}

impl From<String> for Trouble {
    fn from(why: String) -> Self {
        Self { why, login: false }
    }
}

/// How a server is reached. It may hold secrets: only `place` is made to be shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum Reach {
    /// It answers at an address.
    Http {
        /// The address.
        url: String,
        /// What it asks for with each request.
        #[serde(default)]
        headers: BTreeMap<String, String>,
    },
    /// It is a program of this machine, spoken to by its input and output.
    Command {
        /// The program.
        command: String,
        /// What it is given.
        #[serde(default)]
        args: Vec<String>,
        /// Added to its environment.
        #[serde(default)]
        env: BTreeMap<String, String>,
    },
}

/// Something a server can do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    /// What the server calls it.
    pub name: String,
    /// What it does, in the words of the server.
    pub about: String,
    /// What it takes, as a JSON schema.
    pub takes: Value,
    /// It says that it changes nothing.
    pub reads: bool,
}

/// A tool, as the agent is told of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lent {
    /// What it calls it.
    pub name: String,
    /// What it does.
    #[serde(rename = "description")]
    pub about: String,
    /// What it takes, as a JSON schema.
    #[serde(rename = "parameters")]
    pub takes: Value,
}

/// A tool lent for a turn, and where it comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct Loan {
    /// What the agent is told.
    pub lent: Lent,
    /// The server that has it.
    pub server: String,
    /// What this server calls it.
    pub tool: String,
    /// It may change something, as far as its server says.
    pub acts: bool,
}

impl Server {
    /// A server that was not asked anything yet.
    pub fn new(name: String, reach: Reach) -> Self {
        Self {
            name,
            reach,
            on: true,
            tools: Vec::new(),
            ticks: BTreeMap::new(),
            login: None,
            pass: None,
        }
    }

    /// Whether the user can log in there: it has an address, and nothing says who asks already.
    pub fn takes_login(&self) -> bool {
        match &self.reach {
            Reach::Http { headers, .. } => !headers
                .keys()
                .any(|name| name.eq_ignore_ascii_case(AUTHORIZATION)),
            Reach::Command { .. } => false,
        }
    }

    /// Whether a tool is lent when the server is on.
    pub fn lends(&self, tool: &Tool) -> bool {
        self.ticks.get(&tool.name).copied().unwrap_or(tool.reads)
    }

    /// The tools that are lent when the server is on.
    pub fn loans(&self) -> impl Iterator<Item = (&Tool, Loan)> {
        let lent = self.tools.iter().filter(|tool| self.lends(tool));
        lent.map(|tool| {
            let loan = Loan {
                lent: Lent {
                    name: format!("{}{BETWEEN}{}", told(&self.name), told(&tool.name)),
                    about: tool.about.clone(),
                    takes: tool.takes.clone(),
                },
                server: self.name.clone(),
                tool: tool.name.clone(),
                acts: !tool.reads,
            };
            (tool, loan)
        })
    }
}

impl Reach {
    /// Where it is, without what opens it.
    pub fn place(&self) -> String {
        match self {
            Self::Http { url, .. } => {
                let bare = url.split(['?', '#']).next().unwrap_or_default();
                match (bare.split_once("://"), bare.rsplit_once('@')) {
                    (Some((scheme, _)), Some((_, host))) => format!("{scheme}://{host}"),
                    _ => bare.into(),
                }
            }
            Self::Command { command, args, .. } => {
                let words = std::iter::once(command).chain(args);
                words.map(String::as_str).collect::<Vec<_>>().join(" ")
            }
        }
    }

    /// A text about it, without what opens it: an error tells the whole address.
    pub fn hide(&self, text: &str) -> String {
        match self {
            Self::Http { url, .. } => text.replace(url.as_str(), &self.place()),
            Self::Command { .. } => text.into(),
        }
    }
}

/// The tools lent for a turn. Without `acts`, only the ones that say they change nothing.
pub fn lent(servers: &[Server], acts: bool) -> Vec<Loan> {
    let mut names = BTreeSet::new();
    let loans = servers
        .iter()
        .filter(|server| server.on)
        .flat_map(Server::loans);
    loans
        .filter(|(tool, _)| acts || tool.reads)
        // Two names that only differ by a sign the model cannot write: the first one has it.
        .filter(|(_, loan)| names.insert(loan.lent.name.clone()))
        .map(|(_, loan)| loan)
        .collect()
}

/// The server and the tool in the name the agent uses. `None` for a tool of Fennec.
pub fn parts(name: &str) -> Option<(&str, &str)> {
    name.split_once(BETWEEN)
}

/// Whether a server can have this name: it is in the name of its tools.
pub fn is_name(name: &str) -> bool {
    let fits = |c: char| c.is_ascii_alphanumeric() || "-_".contains(c);
    (1..=LONGEST).contains(&name.len()) && name.chars().all(fits) && !name.contains(BETWEEN)
}

/// The servers the user set in Claude Code, from its settings. What cannot be used here is left out.
pub fn of_claude(settings: &str) -> Vec<Server> {
    /// Only what is needed: the rest of this file is none of our business.
    #[derive(Deserialize)]
    struct Settings {
        #[serde(default, rename = "mcpServers")]
        servers: BTreeMap<String, Value>,
    }
    /// The two ways of being reached, told apart by what they have.
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Entry {
        Http {
            url: String,
            #[serde(default)]
            headers: BTreeMap<String, String>,
        },
        Command {
            command: String,
            #[serde(default)]
            args: Vec<String>,
            #[serde(default)]
            env: BTreeMap<String, String>,
        },
    }
    let settings = serde_json::from_str::<Settings>(settings);
    let servers = settings.map(|read| read.servers).unwrap_or_default();
    let read = servers.into_iter().filter(|(name, _)| is_name(name));
    read.filter_map(|(name, entry)| {
        let reach = match serde_json::from_value(entry).ok()? {
            Entry::Http { url, headers } => Reach::Http { url, headers },
            Entry::Command { command, args, env } => Reach::Command { command, args, env },
        };
        Some(Server::new(name, reach))
    })
    .collect()
}

/// A name with only the signs a model can be given in the name of a tool.
fn told(name: &str) -> String {
    let fits = |c: char| c.is_ascii_alphanumeric() || "-_".contains(c);
    name.chars()
        .map(|c| if fits(c) { c } else { '_' })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn tool(name: &str, reads: bool) -> Tool {
        Tool {
            name: name.into(),
            about: String::new(),
            takes: json!({}),
            reads,
        }
    }

    fn server(name: &str, tools: Vec<Tool>) -> Server {
        let url = "http://box/mcp".into();
        let reach = Reach::Http {
            url,
            headers: BTreeMap::new(),
        };
        Server {
            tools,
            ..Server::new(name.into(), reach)
        }
    }

    #[test]
    fn what_changes_something_waits_for_the_user_and_for_a_turn_that_may_act() {
        let mut box_ = server("box", vec![tool("look", true), tool("drop", false)]);
        let names = |server: &Server, acts| {
            let loans = lent(std::slice::from_ref(server), acts);
            loans.into_iter().map(|loan| loan.tool).collect::<Vec<_>>()
        };
        assert_eq!(names(&box_, true), ["look"]);
        box_.ticks.insert("drop".into(), true);
        assert_eq!(names(&box_, true), ["look", "drop"]);
        assert_eq!(names(&box_, false), ["look"]);
        box_.ticks.insert("look".into(), false);
        assert!(names(&box_, false).is_empty());
        box_.on = false;
        assert!(names(&box_, true).is_empty());
    }

    #[test]
    fn a_tool_is_told_under_a_name_a_model_can_write_and_never_twice() {
        let box_ = server("box", vec![tool("a.b/c", true), tool("a_b_c", true)]);
        let loans = lent(&[box_], true);
        assert_eq!(loans.len(), 1);
        assert_eq!(
            (loans[0].lent.name.as_str(), loans[0].tool.as_str()),
            ("box__a_b_c", "a.b/c")
        );
        assert_eq!(parts("box__a_b_c"), Some(("box", "a_b_c")));
        assert_eq!(parts("web_search"), None);
    }

    #[test]
    fn an_error_says_nothing_of_what_opens_it() {
        let reach = Reach::Http {
            url: "https://box/mcp?key=abc".into(),
            headers: BTreeMap::new(),
        };
        let told = reach.hide("no answer from (https://box/mcp?key=abc)");
        assert_eq!(told, "no answer from (https://box/mcp)");
    }

    #[test]
    fn a_place_says_nothing_of_what_opens_it() {
        let place = |url: &str| {
            let headers = [("Authorization".into(), "Bearer hush".into())].into();
            Reach::Http {
                url: url.into(),
                headers,
            }
            .place()
        };
        assert_eq!(place("https://box/mcp?key=hush"), "https://box/mcp");
        assert_eq!(place("https://me:hush@box/mcp"), "https://box/mcp");
        let command = Reach::Command {
            command: "npx".into(),
            args: vec!["server".into()],
            env: [("TOKEN".into(), "hush".into())].into(),
        };
        assert_eq!(command.place(), "npx server");
    }

    #[test]
    fn a_name_holds_in_the_name_of_a_tool() {
        assert!(is_name("victoria-logs") && is_name("a_b"));
        for bad in ["", "a b", "a__b", "é", &"x".repeat(33)] {
            assert!(!is_name(bad), "{bad}");
        }
    }

    #[test]
    fn the_servers_of_claude_code_are_read() {
        let settings = json!({
            "other": 1,
            "mcpServers": {
                "mem0": { "type": "http", "url": "https://box/mcp", "headers": { "A": "b" } },
                "play": { "type": "stdio", "command": "npx", "args": ["x"], "env": {} },
                "no name": { "command": "x" },
                "odd": { "type": "what" },
            },
        });
        let read = of_claude(&settings.to_string());
        let names: Vec<_> = read.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["mem0", "play"]);
        assert!(matches!(&read[0].reach, Reach::Http { headers, .. } if headers["A"] == "b"));
        assert!(matches!(&read[1].reach, Reach::Command { args, .. } if args == &["x"]));
        assert!(of_claude("{").is_empty() && of_claude("{}").is_empty());
    }
}

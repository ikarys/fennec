//! The settings of the MCP servers: how each one is, and what the agent can do with it.

use serde::Serialize;

use crate::mcp::{AUTHORIZATION, BEARER, Reach, Server, Trouble};
use crate::text::{kilo, plural};

/// The part of the settings screen about MCP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct McpView {
    /// The servers, in the order they were added.
    pub servers: Vec<McpLine>,
    /// The ones of Claude Code that are not here.
    pub found: Vec<String>,
}

/// A server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct McpLine {
    /// What the user calls it.
    pub name: String,
    /// Where it is, without what opens it.
    pub place: String,
    /// Its tools are lent to the agent.
    pub on: bool,
    /// How many are, and what they cost.
    pub note: String,
    /// Why it cannot be used, "" when it can.
    pub trouble: String,
    /// Where the login of the user is.
    pub login: Login,
    /// What it can do.
    pub tools: Vec<McpTool>,
    /// What can be changed about it.
    pub form: McpForm,
}

/// Where the login of the user to a server is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Login {
    /// There is none to do.
    None,
    /// The user has to log in.
    Needed,
    /// The user is logged in.
    Done,
}

/// How a server is set, without any secret: it says which ones are kept, never what they are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct McpForm {
    /// Its address, or the command that starts it. Sent back as it is, nothing of it changes.
    pub at: String,
    /// What opens it.
    pub by: By,
    /// The names of the headers, or of the variables of the command, that have a value.
    pub kept: Vec<String>,
    /// The id of Fennec there, "" when it registers by itself.
    pub client: String,
    /// A secret goes with this id.
    pub has_secret: bool,
    /// What is asked for at the login.
    pub scopes: String,
}

/// What opens a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum By {
    /// Nothing is asked for.
    Nothing,
    /// An API key.
    Key,
    /// Headers of its own.
    Headers,
    /// A login of the user.
    Login,
}

impl McpForm {
    /// The settings of a server, for who changes them.
    fn of(server: &Server) -> Self {
        let kept: Vec<String> = match &server.reach {
            Reach::Http { headers, .. } => headers.keys().cloned().collect(),
            Reach::Command { env, .. } => env.keys().cloned().collect(),
        };
        let by = match &server.reach {
            Reach::Command { .. } => By::Nothing,
            _ if server.login.is_some() => By::Login,
            Reach::Http { headers, .. } => match headers.iter().next() {
                None => By::Nothing,
                Some((name, value))
                    if headers.len() == 1
                        && name.eq_ignore_ascii_case(AUTHORIZATION)
                        && value.starts_with(BEARER) =>
                {
                    By::Key
                }
                Some(_) => By::Headers,
            },
        };
        let client = server.login.clone().unwrap_or_default();
        Self {
            at: server.reach.place(),
            by,
            kept,
            has_secret: !client.secret.is_empty(),
            client: client.id,
            scopes: client.scopes.join(" "),
        }
    }
}

impl Login {
    /// Where it is, once the server said what it had to.
    fn of(server: &Server, trouble: &Trouble) -> Self {
        match (server.pass.is_some(), trouble.login) {
            _ if !server.takes_login() => Self::None,
            // What it left does not open any more.
            (_, true) => Self::Needed,
            (true, false) => Self::Done,
            (false, false) if server.login.is_some() => Self::Needed,
            (false, false) => Self::None,
        }
    }
}

/// Something a server can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct McpTool {
    /// What the server calls it.
    pub name: String,
    /// What it does, in the words of the server.
    pub about: String,
    /// It does not say that it changes nothing.
    pub acts: bool,
    /// The agent has it, when the server is on.
    pub on: bool,
}

impl McpLine {
    /// The line of a server. `trouble` is what went wrong the last time it was asked.
    pub fn of(server: &Server, trouble: &Trouble) -> Self {
        let login = Login::of(server, trouble);
        let loans: Vec<_> = server.loans().collect();
        let written = loans
            .iter()
            .filter_map(|(_, loan)| serde_json::to_string(&loan.lent).ok());
        // Four characters for a token, near enough to choose by.
        let tokens = written
            .map(|text| text.chars().count())
            .sum::<usize>()
            .div_ceil(4);
        Self {
            name: server.name.clone(),
            place: server.reach.place(),
            on: server.on,
            note: match (server.on, loans.len()) {
                (false, _) => "Off".into(),
                (_, 0) => format!("None of {} on", plural(server.tools.len(), "tool")),
                (_, on) => format!(
                    "{on} of {} on: about {} tokens in every request",
                    plural(server.tools.len(), "tool"),
                    kilo(tokens as u64)
                ),
            },
            trouble: match (trouble.login, login) {
                (true, Login::Needed) => "It asks you to log in".into(),
                (true, _) => "It refuses the key it is given".into(),
                _ => trouble.why.clone(),
            },
            login,
            tools: server
                .tools
                .iter()
                .map(|tool| McpTool {
                    name: tool.name.clone(),
                    about: tool.about.clone(),
                    acts: !tool.reads,
                    on: server.lends(tool),
                })
                .collect(),
            form: McpForm::of(server),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::mcp::{Client, Tool};

    #[test]
    fn a_line_says_what_is_lent_and_what_it_costs() {
        let tool = |name: &str, reads| Tool {
            name: name.into(),
            about: "Does it.".into(),
            takes: json!({}),
            reads,
        };
        let reach = Reach::Command {
            command: "box".into(),
            args: Vec::new(),
            env: [("TOKEN".into(), "hush".into())].into(),
        };
        let mut server = Server::new("box".into(), reach);
        let fine = Trouble::default();
        assert_eq!(McpLine::of(&server, &fine).note, "None of 0 tools on");
        server.tools = vec![tool("look", true), tool("drop", false)];
        let line = McpLine::of(&server, &Trouble::from("late".to_owned()));
        assert_eq!(
            line.note,
            "1 of 2 tools on: about 16 tokens in every request"
        );
        assert_eq!((line.tools[0].on, line.tools[0].acts), (true, false));
        assert_eq!((line.tools[1].on, line.tools[1].acts), (false, true));
        assert_eq!(line.trouble, "late");
        assert!(!serde_json::to_string(&line).unwrap().contains("hush"));
        server.on = false;
        assert_eq!(McpLine::of(&server, &fine).note, "Off");
    }

    /// A server at an address, with these headers.
    fn at(headers: &[(&str, &str)]) -> Server {
        let headers = headers.iter().map(|(a, b)| ((*a).into(), (*b).into()));
        let reach = Reach::Http {
            url: "https://box/mcp?key=hush".into(),
            headers: headers.collect(),
        };
        Server::new("box".into(), reach)
    }

    #[test]
    fn a_login_is_offered_where_it_can_be_done() {
        let login = |server: &Server, login| {
            let why = "401".into();
            McpLine::of(server, &Trouble { why, login })
        };
        let mut server = at(&[]);
        assert_eq!(login(&server, false).login, Login::None);
        let asked = login(&server, true);
        assert_eq!(asked.login, Login::Needed);
        assert_eq!(asked.trouble, "It asks you to log in");
        server.login = Some(Client::default());
        assert_eq!(login(&server, false).login, Login::Needed);
        server.pass = Some(json!("hush"));
        assert_eq!(login(&server, false).login, Login::Done);
        assert_eq!(login(&server, true).login, Login::Needed);

        let refused = login(&at(&[("authorization", "Bearer hush")]), true);
        assert_eq!(refused.login, Login::None);
        assert_eq!(refused.trouble, "It refuses the key it is given");
    }

    #[test]
    fn a_form_says_what_is_kept_and_never_its_value() {
        let form = |server: &Server| McpForm::of(server);
        assert_eq!(form(&at(&[])).by, By::Nothing);
        assert_eq!(form(&at(&[("Authorization", "Bearer hush")])).by, By::Key);
        assert_eq!(
            form(&at(&[("Authorization", "Basic hush")])).by,
            By::Headers
        );
        let mut server = at(&[("X-Key", "hush"), ("X-Team", "hush")]);
        assert_eq!(form(&server).by, By::Headers);
        assert_eq!(form(&server).kept, ["X-Key", "X-Team"]);
        server.login = Some(Client {
            id: "fennec".into(),
            secret: "hush".into(),
            scopes: vec!["read".into(), "write".into()],
        });
        server.pass = Some(json!("hush"));
        let line = McpLine::of(&server, &Trouble::default());
        assert_eq!((line.form.by, line.form.has_secret), (By::Login, true));
        assert_eq!(line.form.scopes, "read write");
        assert!(!serde_json::to_string(&line).unwrap().contains("hush"));
    }
}

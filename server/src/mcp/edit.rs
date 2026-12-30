//! What the user changes about the MCP servers.

use std::collections::BTreeMap;

use fennec_core::mcp::{AUTHORIZATION, BEARER, Client, Reach, Server, is_name};
use serde::Deserialize;

use crate::error::{ApiError, Result};

/// One change.
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Edit {
    /// One more server.
    Add {
        /// What to call it.
        name: String,
        /// Its address, or the command that starts it.
        at: String,
        /// What opens it.
        way: Way,
    },
    /// Sets a server again. What was kept and is left empty stays.
    Change {
        /// Its name.
        name: String,
        /// What to call it from now on.
        to: String,
        /// Its address, or the command that starts it, as shown when it is the same.
        at: String,
        /// What opens it.
        way: Way,
    },
    /// Forgets the login of the user to a server.
    Disconnect {
        /// Its name.
        name: String,
    },
    /// Takes the servers of Claude Code that are not here.
    Import,
    /// Forgets a server.
    Remove {
        /// Its name.
        name: String,
    },
    /// Lends the tools of a server, or no more.
    Turn {
        /// Its name.
        name: String,
        /// They are lent.
        on: bool,
    },
    /// Lends a tool, or not.
    Tick {
        /// The server.
        name: String,
        /// What it calls the tool.
        tool: String,
        /// It is lent.
        on: bool,
    },
    /// Asks a server again what it can do.
    Look {
        /// Its name.
        name: String,
    },
}

/// What opens a server.
#[derive(Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum Way {
    /// Nothing is asked for.
    Nothing,
    /// An API key.
    Key {
        /// The key.
        key: String,
    },
    /// Headers of its own.
    Headers {
        /// All of them.
        headers: Vec<Header>,
    },
    /// A login of the user. All of it can be empty: Fennec then registers there by itself.
    Login {
        /// The id of Fennec there.
        client: String,
        /// The secret that goes with it.
        secret: String,
        /// What to ask for, with spaces between.
        scopes: String,
    },
}

/// A header to send with each request.
#[derive(Deserialize)]
pub struct Header {
    /// Its name.
    name: String,
    /// What it says.
    value: String,
}

impl Edit {
    /// Makes the change. `found` are the servers to take from Claude Code. Gives the ones to ask what they can do.
    pub fn make(self, servers: &mut Vec<Server>, found: Vec<Server>) -> Result<Vec<String>> {
        match self {
            Self::Add { name, at, way } => {
                let name = free(&name, None, servers)?;
                let (reach, login) = set(&at, way, None)?;
                servers.push(Server {
                    login,
                    ..Server::new(name.clone(), reach)
                });
                Ok(vec![name])
            }
            Self::Change { name, to, at, way } => {
                let to = free(&to, Some(&name), servers)?;
                let server = named(servers, &name)?;
                let (reach, login) = set(&at, way, Some(server))?;
                let moved = server.reach.place() != reach.place();
                if moved || server.login != login {
                    // What a login left is only good for who gave it.
                    server.pass = None;
                }
                (server.reach, server.login) = (reach, login);
                server.name.clone_from(&to);
                Ok(vec![to])
            }
            Self::Disconnect { name } => {
                named(servers, &name)?.pass = None;
                Ok(vec![name])
            }
            Self::Import => {
                let names = found.iter().map(|one| one.name.clone()).collect();
                servers.extend(found);
                Ok(names)
            }
            Self::Remove { name } => {
                servers.retain(|one| one.name != name);
                Ok(Vec::new())
            }
            Self::Turn { name, on } => {
                named(servers, &name)?.on = on;
                Ok(if on { vec![name] } else { Vec::new() })
            }
            Self::Tick { name, tool, on } => {
                named(servers, &name)?.ticks.insert(tool, on);
                Ok(Vec::new())
            }
            Self::Look { name } => named(servers, &name).map(|_| vec![name]),
        }
    }
}

/// A server, by its name.
fn named<'a>(servers: &'a mut [Server], name: &str) -> Result<&'a mut Server> {
    let found = servers.iter_mut().find(|one| one.name == name);
    found.ok_or_else(|| ApiError::missing(format!("There is no server named {name}")))
}

/// How a server is reached, from what was typed. What was not typed again is taken from what it was.
fn set(at: &str, way: Way, old: Option<&Server>) -> Result<(Reach, Option<Client>)> {
    let at = at.trim();
    let same = old.filter(|old| old.reach.place() == at);
    let url = match same.map(|old| &old.reach) {
        Some(Reach::Http { url, .. }) => Some(url.clone()),
        _ if at.starts_with("http://") || at.starts_with("https://") => Some(at.into()),
        _ => None,
    };
    if let Some(url) = url {
        let (headers, login) = way.read(old)?;
        return Ok((Reach::Http { url, headers }, login));
    }
    if !matches!(way, Way::Nothing) {
        let message =
            "A command has no key: put what it needs before it, like TOKEN=abc npx server";
        return Err(ApiError::invalid(message));
    }
    program(at, old).map(|reach| (reach, None))
}

/// The program a command starts. The variables that were not typed again stay, one set to nothing goes.
fn program(at: &str, old: Option<&Server>) -> Result<Reach> {
    let old = old.map(|old| (&old.reach, old.reach.place()));
    // The line that is shown lost its quotes: left as it is, it says nothing new.
    let same = match &old {
        Some((Reach::Command { command, args, .. }, place)) => at
            .strip_suffix(place.as_str())
            .map(|before| (before, command, args)),
        _ => None,
    };
    let words = shlex::split(same.map_or(at, |(before, ..)| before)).unwrap_or_default();
    let mut env = match &old {
        Some((Reach::Command { env, .. }, _)) => env.clone(),
        _ => BTreeMap::new(),
    };
    let mut words = words.into_iter().peekable();
    while let Some((name, value)) = words.peek().and_then(|word| variable(word)) {
        env.insert(name, value);
        words.next();
    }
    if old.is_some() {
        env.retain(|_, value| !value.is_empty());
    }
    let (command, args) = match (words.next(), same) {
        (None, Some((_, command, args))) => (command.clone(), args.clone()),
        // Something else than variables before the line that was shown: all of it is a new one.
        (Some(_), Some(_)) => {
            let typed = shlex::split(at).unwrap_or_default();
            let mut typed = typed
                .into_iter()
                .skip_while(|word| variable(word).is_some());
            (typed.next().unwrap_or_default(), typed.collect())
        }
        (Some(command), None) => (command, words.collect()),
        (None, None) => {
            let message =
                "Give an address, like https://box/mcp, or a command, like npx some-server";
            return Err(ApiError::invalid(message));
        }
    };
    Ok(Reach::Command { command, args, env })
}

impl Way {
    /// The headers to send and the login to do. What is left empty is taken from what it was.
    fn read(self, old: Option<&Server>) -> Result<(BTreeMap<String, String>, Option<Client>)> {
        let before = |name: &str| match old.map(|old| &old.reach) {
            Some(Reach::Http { headers, .. }) => headers
                .iter()
                .find(|(one, _)| one.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.clone()),
            _ => None,
        };
        let none = BTreeMap::new();
        match self {
            Self::Nothing => Ok((none, None)),
            Self::Key { key } => {
                let key = key.trim();
                let whole = match key.strip_prefix(BEARER).unwrap_or(key) {
                    "" => before(AUTHORIZATION).filter(|value| value.starts_with(BEARER)),
                    key => Some(format!("{BEARER}{key}")),
                };
                let whole = whole.ok_or_else(|| ApiError::invalid("Give the API key"))?;
                Ok(([(AUTHORIZATION.into(), whole)].into(), None))
            }
            Self::Headers { headers } => {
                let mut sent = none;
                for Header { name, value } in headers {
                    let (name, value) = (name.trim(), value.trim());
                    if name.is_empty() && value.is_empty() {
                        continue;
                    }
                    if name.is_empty() {
                        return Err(ApiError::invalid("Give a name to each header"));
                    }
                    let value = match value {
                        "" => before(name),
                        value => Some(value.into()),
                    };
                    let value = value
                        .ok_or_else(|| ApiError::invalid(format!("Give a value to {name}")))?;
                    sent.insert(name.into(), value);
                }
                if sent.is_empty() {
                    return Err(ApiError::invalid("Give at least one header"));
                }
                Ok((sent, None))
            }
            Self::Login {
                client,
                secret,
                scopes,
            } => {
                let (id, secret) = (client.trim(), secret.trim());
                if id.is_empty() && !secret.is_empty() {
                    let message = "Give the client ID this secret goes with";
                    return Err(ApiError::invalid(message));
                }
                let known = old.and_then(|old| old.login.as_ref());
                let known = known.filter(|known| secret.is_empty() && known.id == id);
                let scopes = scopes.split([' ', ',']).filter(|scope| !scope.is_empty());
                let login = Client {
                    id: id.into(),
                    secret: known.map_or_else(|| secret.into(), |known| known.secret.clone()),
                    scopes: scopes.map(Into::into).collect(),
                };
                Ok((none, Some(login)))
            }
        }
    }
}

/// The name of a server, when it can have it: `old` is the one it has.
fn free(name: &str, old: Option<&str>, servers: &[Server]) -> Result<String> {
    let name = name.trim();
    if !is_name(name) {
        let message = "Give it a short name, with letters, digits, - and _ only";
        return Err(ApiError::invalid(message));
    }
    if old != Some(name) && servers.iter().any(|one| one.name == name) {
        return Err(ApiError::busy(format!(
            "There is a server named {name} already"
        )));
    }
    Ok(name.into())
}

/// A variable set before a command: `NAME=value`.
fn variable(word: &str) -> Option<(String, String)> {
    let (name, value) = word.split_once('=')?;
    let fits = |c: char| c.is_ascii_alphanumeric() || c == '_';
    (!name.is_empty() && name.chars().all(fits)).then(|| (name.into(), value.into()))
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    /// What opens a server, as the page sends it.
    fn way(sent: serde_json::Value) -> Way {
        from_value(sent).unwrap()
    }

    fn key(key: &str) -> Way {
        way(json!({ "by": "key", "key": key }))
    }

    fn headers(pairs: &[(&str, &str)]) -> Way {
        let headers: Vec<_> = pairs
            .iter()
            .map(|(name, value)| json!({ "name": name, "value": value }))
            .collect();
        way(json!({ "by": "headers", "headers": headers }))
    }

    fn login(client: &str, secret: &str) -> Way {
        way(json!({ "by": "login", "client": client, "secret": secret, "scopes": "a, b" }))
    }

    /// The server that is set this way, from what it was.
    fn made(at: &str, way: Way, old: Option<&Server>) -> Result<Server> {
        let (reach, login) = set(at, way, old)?;
        Ok(Server {
            login,
            ..Server::new("box".into(), reach)
        })
    }

    /// What is sent to it.
    fn sent(server: &Server) -> Vec<(&str, &str)> {
        let Reach::Http { headers, .. } = &server.reach else {
            panic!("an address");
        };
        let pairs = headers.iter();
        pairs.map(|(a, b)| (a.as_str(), b.as_str())).collect()
    }

    #[test]
    fn an_address_is_opened_by_a_key_headers_or_a_login() {
        let at = |way| made(" https://box/mcp ", way, None);
        assert_eq!(sent(&at(Way::Nothing).unwrap()), []);
        for typed in [" abc ", "Bearer abc"] {
            let server = at(key(typed)).unwrap();
            assert_eq!(sent(&server), [("Authorization", "Bearer abc")]);
        }
        let two = at(headers(&[("X-Key", " a:b "), ("", ""), ("X-Team", "c")])).unwrap();
        assert_eq!(sent(&two), [("X-Key", "a:b"), ("X-Team", "c")]);
        let known = at(login(" fennec ", "hush")).unwrap().login.unwrap();
        assert_eq!(
            (known.id.as_str(), known.secret.as_str()),
            ("fennec", "hush")
        );
        assert_eq!(known.scopes, ["a", "b"]);
        assert!(at(login("", "")).is_ok());
        for bad in [
            key(" "),
            headers(&[]),
            headers(&[("X-Key", "")]),
            headers(&[("", "a")]),
            login("", "hush"),
        ] {
            assert_eq!(at(bad).unwrap_err().status, 400);
        }
    }

    #[test]
    fn what_is_left_empty_stays_as_it_was() {
        let old = made("https://box/mcp?key=hush", key("abc"), None).unwrap();
        let shown = old.reach.place();
        assert_eq!(made(&shown, key(""), Some(&old)).unwrap(), old);
        let moved = made("https://new/mcp", key(""), Some(&old)).unwrap();
        assert_eq!(moved.reach.place(), "https://new/mcp");
        assert_eq!(sent(&moved), sent(&old));

        let old = made(&shown, headers(&[("A", "1"), ("B", "2")]), None).unwrap();
        let less = made(&shown, headers(&[("a", ""), ("C", "3")]), Some(&old)).unwrap();
        assert_eq!(sent(&less), [("C", "3"), ("a", "1")]);

        let old = made(&shown, login("fennec", "hush"), None).unwrap();
        assert_eq!(made(&shown, login("fennec", ""), Some(&old)).unwrap(), old);
        let other = made(&shown, login("other", ""), Some(&old)).unwrap();
        assert_eq!(other.login.unwrap().secret, "");
    }

    #[test]
    fn a_command_is_read_as_a_shell_would() {
        let typed = "TOKEN='a b' npx -y server --at=home \"my folder\"";
        let expected = |env: &[(&str, &str)]| {
            let env = env.iter().map(|(a, b)| ((*a).into(), (*b).into()));
            Reach::Command {
                command: "npx".into(),
                args: ["-y", "server", "--at=home", "my folder"]
                    .map(Into::into)
                    .into(),
                env: env.collect(),
            }
        };
        let old = made(typed, Way::Nothing, None).unwrap();
        assert_eq!(old.reach, expected(&[("TOKEN", "a b")]));
        for bad in ["", "TOKEN=a", "npx 'half"] {
            assert!(made(bad, Way::Nothing, None).is_err(), "{bad}");
        }
        assert!(made("npx server", key("abc"), None).is_err());

        let again = |typed: &str| made(typed, Way::Nothing, Some(&old)).unwrap().reach;
        let shown = old.reach.place();
        assert_eq!(again(&shown), old.reach);
        let more = again(&format!("TOKEN= KIND=x {shown}"));
        assert_eq!(more, expected(&[("KIND", "x")]));
        let Reach::Command { command, args, env } = again(&format!("uvx {shown}")) else {
            panic!("a command");
        };
        assert_eq!((command.as_str(), args[0].as_str()), ("uvx", "npx"));
        assert_eq!(env["TOKEN"], "a b");
    }

    #[test]
    fn two_servers_cannot_have_one_name() {
        let mut servers = Vec::new();
        let mut make = |edit: serde_json::Value| {
            let edit: Edit = from_value(edit).unwrap();
            edit.make(&mut servers, Vec::new())
        };
        let nothing = json!({ "by": "nothing" });
        let add = |name: &str| json!({ "do": "add", "name": name, "at": "box", "way": nothing });
        assert_eq!(make(add(" box ")).unwrap(), ["box"]);
        assert_eq!(make(add("box")).unwrap_err().status, 409);
        assert_eq!(make(add("a b")).unwrap_err().status, 400);
        assert_eq!(make(add("bin")).unwrap(), ["bin"]);
        let call = |to: &str| json!({ "do": "change", "name": "box", "to": to, "at": "box", "way": nothing });
        assert_eq!(make(call("bin")).unwrap_err().status, 409);
        assert_eq!(make(call("box")).unwrap(), ["box"]);
        assert_eq!(make(call("crate")).unwrap(), ["crate"]);
    }

    #[test]
    fn what_a_login_left_goes_with_what_it_was_for() {
        let start = || Server {
            pass: Some(json!("tokens")),
            ..made("https://box/mcp", login("", ""), None).unwrap()
        };
        let after = |at: &str, way: Way| {
            let mut servers = vec![start()];
            let edit = Edit::Change {
                name: "box".into(),
                to: "new".into(),
                at: at.into(),
                way,
            };
            edit.make(&mut servers, Vec::new()).unwrap();
            servers.remove(0).pass.is_some()
        };
        assert!(after("https://box/mcp", login("", "")));
        assert!(!after("https://evil/mcp", login("", "")));
        assert!(!after("https://box/mcp", login("other", "")));
        assert!(!after("https://box/mcp", key("abc")));
    }
}

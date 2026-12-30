//! What the user changes about the MCP servers.

use std::collections::BTreeMap;

use fennec_core::mcp::{Reach, Server, is_name};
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
        /// What its address asks for: `Name: value`, or a token alone.
        #[serde(default)]
        header: String,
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

impl Edit {
    /// Makes the change. `found` are the servers to take from Claude Code. Gives the ones to ask what they can do.
    pub fn make(self, servers: &mut Vec<Server>, found: Vec<Server>) -> Result<Vec<String>> {
        match self {
            Self::Add { name, at, header } => {
                let name = name.trim();
                if !is_name(name) {
                    let message = "Give it a short name, with letters, digits, - and _ only";
                    return Err(ApiError::invalid(message));
                }
                if servers.iter().any(|one| one.name == name) {
                    return Err(ApiError::busy(format!(
                        "There is a server named {name} already"
                    )));
                }
                servers.push(Server::new(name.into(), reach(&at, &header)?));
                Ok(vec![name.into()])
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

/// How a server is reached, from what was typed.
fn reach(at: &str, header: &str) -> Result<Reach> {
    let (at, header) = (at.trim(), header.trim());
    if at.starts_with("http://") || at.starts_with("https://") {
        let header = match header.split_once(':') {
            _ if header.is_empty() => None,
            Some((name, value)) => Some((name.trim().into(), value.trim().into())),
            None => Some(("Authorization".into(), format!("Bearer {header}"))),
        };
        return Ok(Reach::Http {
            url: at.into(),
            headers: header.into_iter().collect(),
        });
    }
    if !header.is_empty() {
        let message =
            "A command has no header: put what it needs before it, like TOKEN=abc npx server";
        return Err(ApiError::invalid(message));
    }
    let words = shlex::split(at).unwrap_or_default();
    let mut env = BTreeMap::new();
    let mut words = words.into_iter().peekable();
    while let Some((name, value)) = words.peek().and_then(|word| variable(word)) {
        env.insert(name, value);
        words.next();
    }
    let Some(command) = words.next() else {
        let message = "Give an address, like https://box/mcp, or a command, like npx some-server";
        return Err(ApiError::invalid(message));
    };
    Ok(Reach::Command {
        command,
        args: words.collect(),
        env,
    })
}

/// A variable set before a command: `NAME=value`.
fn variable(word: &str) -> Option<(String, String)> {
    let (name, value) = word.split_once('=')?;
    let fits = |c: char| c.is_ascii_alphanumeric() || c == '_';
    (!name.is_empty() && name.chars().all(fits)).then(|| (name.into(), value.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_comes_with_the_header_it_asks_for() {
        let headers = |typed: &str| match reach(" https://box/mcp ", typed).unwrap() {
            Reach::Http { url, headers } => {
                assert_eq!(url, "https://box/mcp");
                headers.into_iter().collect::<Vec<_>>()
            }
            Reach::Command { .. } => panic!("an address"),
        };
        let pair = |name: &str, value: &str| vec![(name.to_owned(), value.to_owned())];
        assert_eq!(headers(""), []);
        assert_eq!(headers(" X-Key: a:b "), pair("X-Key", "a:b"));
        assert_eq!(headers("abc"), pair("Authorization", "Bearer abc"));
    }

    #[test]
    fn a_command_is_read_as_a_shell_would() {
        let typed = "TOKEN='a b' npx -y server --at=home \"my folder\"";
        let expected = Reach::Command {
            command: "npx".into(),
            args: ["-y", "server", "--at=home", "my folder"]
                .map(Into::into)
                .into(),
            env: [("TOKEN".into(), "a b".into())].into(),
        };
        assert_eq!(reach(typed, "").unwrap(), expected);
        for bad in ["", "TOKEN=a", "npx 'half"] {
            assert!(reach(bad, "").is_err(), "{bad}");
        }
        assert!(reach("npx server", "abc").is_err());
    }

    #[test]
    fn two_servers_cannot_have_one_name() {
        let mut servers = Vec::new();
        let mut add = |name: &str| {
            let edit = Edit::Add {
                name: name.into(),
                at: "box".into(),
                header: String::new(),
            };
            edit.make(&mut servers, Vec::new())
        };
        assert_eq!(add(" box ").unwrap(), ["box"]);
        assert_eq!(add("box").unwrap_err().status, 409);
        assert_eq!(add("a b").unwrap_err().status, 400);
    }
}

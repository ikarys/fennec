//! The servers of a project: what the user starts from its folder, on their machine, and where it answers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::conversation::Refused;
use crate::machine::is_plain;

/// The most servers of a project.
const MOST: usize = 20;
/// Longest name, in characters.
const NAME_WIDTH: usize = 40;
/// Longest command, in bytes.
const COMMAND_LENGTH: usize = 2_000;
/// The scripts of a `package.json`, and the recipes of a `justfile`, that start a server when they have one of these names.
const STARTS: [&str; 4] = ["dev", "start", "serve", "preview"];
/// What says which program runs the scripts of a folder. npm when there is none.
const MANAGERS: [(&str, &str); 4] = [
    ("pnpm-lock.yaml", "pnpm"),
    ("yarn.lock", "yarn"),
    ("bun.lock", "bun"),
    ("bun.lockb", "bun"),
];
/// The files of Docker Compose.
const COMPOSE: [&str; 4] = [
    "compose.yaml",
    "compose.yml",
    "docker-compose.yaml",
    "docker-compose.yml",
];
/// The names of a `justfile`.
pub const JUST: [&str; 3] = ["justfile", "Justfile", ".justfile"];
/// The file that lists the scripts of a folder.
pub const PACKAGE: &str = "package.json";
/// The hosts that are this machine, as servers write them.
const HERE: [&str; 5] = ["localhost", "127.0.0.1", "0.0.0.0", "[::1]", "[::]"];

/// How to start a server.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recipe {
    /// What the user calls it.
    pub name: String,
    /// The command, for bash.
    pub command: String,
    /// The folder it starts in, from the one of the project, "" for that one.
    pub inside: String,
    /// Where it listens, when the user says it: given to it as `PORT`. Else its address is read in what it prints.
    pub port: Option<u16>,
}

/// A server of a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    /// Its number, never given twice.
    pub id: u64,
    /// How to start it.
    #[serde(flatten)]
    pub recipe: Recipe,
}

/// The servers of all projects.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Servers {
    /// Those of each folder, the oldest first.
    projects: BTreeMap<String, Vec<Server>>,
    /// The number of the last one.
    last: u64,
}

impl Recipe {
    /// The same, tidied. Refused when it cannot be started, or when a part of it does not show.
    pub fn checked(self) -> Result<Self, Refused> {
        let [name, command, inside] =
            [&self.name, &self.command, &self.inside].map(|text| text.trim());
        if name.is_empty() || name.chars().count() > NAME_WIDTH {
            return Err(Refused("a server has a name, of 40 characters at most"));
        }
        if command.is_empty() || command.len() > COMMAND_LENGTH {
            return Err(Refused(
                "a server has a command, of 2000 characters at most",
            ));
        }
        let one_line = |text: &str| is_plain(text) && !text.contains('\n');
        if ![name, command, inside].into_iter().all(one_line) {
            return Err(Refused("it holds characters that do not show"));
        }
        let inside = inside.trim_end_matches('/');
        let steps_out = |part: &str| matches!(part, ".." | "~");
        if self.inside.trim().starts_with('/') || inside.split('/').any(steps_out) {
            return Err(Refused("its folder is one of the project, such as web"));
        }
        if self.port == Some(0) {
            return Err(Refused("a port goes from 1 to 65535"));
        }
        Ok(Self {
            name: name.into(),
            command: command.into(),
            inside: inside.into(),
            port: self.port,
        })
    }

    /// Whether both start the same thing, or are two ways to start it: the user changed one and kept its name.
    fn is_as(&self, other: &Self) -> bool {
        self.name == other.name || (self.command == other.command && self.inside == other.inside)
    }
}

impl Servers {
    /// Those of a project.
    pub fn of(&self, project: &str) -> &[Server] {
        self.projects.get(project).map_or(&[], Vec::as_slice)
    }

    /// One of a project.
    pub fn get(&self, project: &str, id: u64) -> Result<&Server, Refused> {
        let mut all = self.of(project).iter();
        all.find(|server| server.id == id)
            .ok_or(Refused("this server is gone"))
    }

    /// Adds one to a project, or changes the one of this number. Gives its number.
    pub fn write(
        &mut self,
        project: &str,
        id: Option<u64>,
        recipe: Recipe,
    ) -> Result<u64, Refused> {
        let recipe = recipe.checked()?;
        let all = self.projects.entry(project.into()).or_default();
        if all
            .iter()
            .any(|one| Some(one.id) != id && one.recipe.name == recipe.name)
        {
            return Err(Refused("another server of this project has this name"));
        }
        if let Some(id) = id {
            let known = all.iter_mut().find(|server| server.id == id);
            known.ok_or(Refused("this server is gone"))?.recipe = recipe;
            return Ok(id);
        }
        if all.len() >= MOST {
            return Err(Refused("a project has 20 servers at most"));
        }
        self.last += 1;
        all.push(Server {
            id: self.last,
            recipe,
        });
        Ok(self.last)
    }

    /// Keeps the one an agent asked for: it takes the place of the one of the same name.
    pub fn keep(&mut self, project: &str, recipe: Recipe) -> Result<u64, Refused> {
        let recipe = recipe.checked()?;
        let same = self
            .of(project)
            .iter()
            .find(|one| one.recipe.name == recipe.name);
        self.write(project, same.map(|one| one.id), recipe)
    }

    /// Forgets one.
    pub fn remove(&mut self, project: &str, id: u64) -> Result<(), Refused> {
        self.get(project, id)?;
        if let Some(all) = self.projects.get_mut(project) {
            all.retain(|server| server.id != id);
        }
        self.projects.retain(|_, all| !all.is_empty());
        Ok(())
    }
}

/// The files whose name alone tells something.
pub fn marks() -> impl Iterator<Item = &'static str> {
    MANAGERS.iter().map(|(lock, _)| *lock).chain(COMPOSE)
}

/// What a folder of a project holds that tells how to start it.
#[derive(Debug, Clone, Default)]
pub struct Clues {
    /// Where it is in the project, "" for the project itself.
    pub inside: String,
    /// Its files among the `marks`.
    pub names: Vec<String>,
    /// Its `package.json`, "" without one.
    pub package: String,
    /// Its `justfile`, "" without one.
    pub just: String,
}

/// The servers these folders can start, without those the project has. Nothing in them is run to know it, and a command
/// only holds names that are written here.
pub fn offers(folders: &[Clues], known: &[Server]) -> Vec<Recipe> {
    let all = folders.iter().flat_map(offers_of);
    all.filter(|offer| !known.iter().any(|one| one.recipe.is_as(offer)))
        .collect()
}

/// Those of one folder.
fn offers_of(clues: &Clues) -> Vec<Recipe> {
    let has = |name: &str| clues.names.iter().any(|one| one == name);
    let place = if clues.inside.is_empty() {
        String::new()
    } else {
        format!("{} ", clues.inside)
    };
    let offer = |name: &str, command: String| {
        let recipe = Recipe {
            name: format!("{place}{name}"),
            command,
            inside: clues.inside.clone(),
            port: None,
        };
        // The name of a folder can be anything.
        recipe.checked().ok()
    };
    let recipes = STARTS
        .iter()
        .filter(|name| has_recipe(&clues.just, name))
        .map(|name| offer(&format!("just {name}"), format!("just {name}")));
    let manager = MANAGERS.iter().find(|(lock, _)| has(lock));
    let manager = manager.map_or("npm", |(_, program)| program);
    let package: Value = serde_json::from_str(&clues.package).unwrap_or_default();
    let scripts = STARTS
        .iter()
        .filter(|name| package["scripts"][**name].is_string())
        .map(|name| offer(name, format!("{manager} run {name}")));
    let compose = COMPOSE.iter().any(|name| has(name));
    let compose = compose.then(|| offer("compose", "docker compose up".into()));
    recipes.chain(scripts).chain(compose).flatten().collect()
}

/// Whether a `justfile` has a recipe of this name that needs nothing said.
fn has_recipe(just: &str, name: &str) -> bool {
    just.lines().any(|line| {
        let Some((head, rest)) = line.split_once(':') else {
            return false;
        };
        // `name := value` is no recipe.
        head.trim_start_matches('@') == name && !rest.starts_with('=')
    })
}

/// The first address of this machine in what a server printed. Another one is not given: the user would open it as theirs.
pub fn address(text: &str) -> Option<String> {
    let text = unstyled(text);
    let starts = text.match_indices("http").map(|(at, _)| &text[at..]);
    starts.filter_map(local).next()
}

/// The address at the start of a text, when it is one of this machine.
fn local(text: &str) -> Option<String> {
    let scheme = ["http://", "https://"]
        .into_iter()
        .find(|scheme| text.starts_with(scheme))?;
    let rest = &text[scheme.len()..];
    let host = HERE.into_iter().find(|host| rest.starts_with(host))?;
    let rest = &rest[host.len()..];
    let in_address = |c: char| c.is_ascii_alphanumeric() || ":/?&=%._~+-#".contains(c);
    let rest = &rest[..rest.find(|c| !in_address(c)).unwrap_or(rest.len())];
    let rest = rest.trim_end_matches(['.', ':', '?', '&']);
    let (port, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    // `localhost.elsewhere.com` is elsewhere.
    let holds = port.is_empty() || port.strip_prefix(':')?.parse::<u16>().is_ok();
    // A browser does not open an address that means "all of them".
    let host = if matches!(host, "0.0.0.0" | "[::]") {
        "localhost"
    } else {
        host
    };
    holds.then(|| format!("{scheme}{host}{port}{path}"))
}

/// What a terminal shows, without the marks that colour it or move in it.
pub fn unstyled(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                // A style or a move, up to its letter.
                Some('[') => drop(chars.find(|c| ('\u{40}'..='\u{7e}').contains(c))),
                // A title or a link, up to its bell, or to the `\` that ends it.
                Some(']') => drop(chars.find(|c| matches!(c, '\u{7}' | '\\'))),
                _ => {}
            },
            '\n' | '\t' => out.push(c),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe(name: &str, command: &str, inside: &str) -> Recipe {
        Recipe {
            name: name.into(),
            command: command.into(),
            inside: inside.into(),
            port: None,
        }
    }

    #[test]
    fn a_server_is_added_changed_and_forgotten_in_its_project_only() {
        let mut all = Servers::default();
        let id = all
            .write("/a", None, recipe(" site ", "npm run dev ", "web/"))
            .unwrap();
        assert_eq!(
            all.get("/a", id).unwrap().recipe,
            recipe("site", "npm run dev", "web")
        );
        assert!(all.get("/b", id).is_err() && all.remove("/b", id).is_err());
        assert!(all.write("/b", Some(id), recipe("x", "x", "")).is_err());
        assert!(all.write("/a", None, recipe("site", "x", "")).is_err());
        assert_eq!(all.keep("/a", recipe("site", "just dev", "")).unwrap(), id);
        assert_eq!(all.of("/a").len(), 1);
        all.remove("/a", id).unwrap();
        assert!(all.of("/a").is_empty());
        let next = all.write("/a", None, recipe("site", "x", "")).unwrap();
        assert_ne!(next, id, "a number is never given twice");
    }

    #[test]
    fn what_cannot_start_or_hides_something_is_refused() {
        let wrong = [
            recipe("", "x", ""),
            recipe("x", " ", ""),
            recipe("x", "a\nb", ""),
            recipe("x", "a\u{1b}[8m", ""),
            recipe("x", "a", "/etc"),
            recipe("x", "a", "web/../.."),
            recipe(&"x".repeat(41), "a", ""),
            Recipe {
                port: Some(0),
                ..recipe("x", "a", "")
            },
        ];
        for one in wrong {
            assert!(one.clone().checked().is_err(), "{one:?}");
        }
    }

    #[test]
    fn a_folder_offers_what_it_can_start_and_only_names_written_here() {
        let root = Clues {
            names: vec!["compose.yaml".into()],
            just: "dev := 'x'\nserve port:\n\nstart: build\n  run\ncheck:\n".into(),
            ..Clues::default()
        };
        let web = Clues {
            inside: "web".into(),
            names: vec!["pnpm-lock.yaml".into()],
            package: r#"{"scripts": {"dev": "vite", "dev; rm x": "no", "start": 3}}"#.into(),
            ..Clues::default()
        };
        let broken = Clues {
            inside: "a\u{1b}b".into(),
            names: vec!["compose.yml".into()],
            package: "{".into(),
            ..Clues::default()
        };
        let folders = [root, web, broken];
        let all = offers(&folders, &[]);
        assert_eq!(
            all,
            [
                recipe("just start", "just start", ""),
                recipe("compose", "docker compose up", ""),
                recipe("web dev", "pnpm run dev", "web"),
            ]
        );
        let known = Server {
            id: 1,
            recipe: recipe("mine", "pnpm run dev", "web"),
        };
        assert_eq!(offers(&folders, &[known]).len(), 2);
        let changed = Server {
            id: 1,
            recipe: recipe("web dev", "pnpm run dev --host", "web"),
        };
        assert_eq!(offers(&folders, &[changed]).len(), 2);
    }

    #[test]
    fn the_address_is_read_through_the_colours_and_only_when_it_is_this_machine() {
        let cases = [
            (
                "  \u{1b}[32m➜\u{1b}[39m  Local:   \u{1b}[36mhttp://localhost:\u{1b}[1m5173\u{1b}[22m/\u{1b}[39m",
                Some("http://localhost:5173/"),
            ),
            (
                "Serving HTTP on 0.0.0.0 port 8000 (http://0.0.0.0:8000/) ...",
                Some("http://localhost:8000/"),
            ),
            (
                "see https://vite.dev then http://127.0.0.1:3000.",
                Some("http://127.0.0.1:3000"),
            ),
            ("http://[::1]:80/a?b=c", Some("http://[::1]:80/a?b=c")),
            ("http://localhost.evil.com:80/", None),
            ("http://localhost@evil.com/", Some("http://localhost")),
            ("http://192.168.1.4:3000/", None),
            ("http://localhost:99999/", None),
            ("listening on 3000", None),
        ];
        for (text, wanted) in cases {
            assert_eq!(address(text).as_deref(), wanted, "{text}");
        }
    }
}

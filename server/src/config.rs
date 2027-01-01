//! Settings of the start, read once from the environment. The user sets the rest from the page.

use std::path::{Path, PathBuf};

use crate::error;
use crate::workspace::places::{self, Places};

/// Where model servers of this machine usually are: llama.cpp and llama-swap, vLLM, Ollama, LM Studio.
const USUAL: &str = "http://127.0.0.1:8080/v1 http://127.0.0.1:8000/v1 http://127.0.0.1:11434/v1 http://127.0.0.1:1234/v1";

/// The port when nobody gives one.
pub const PORT: &str = "4780";

/// Where Fennec keeps its data, listens, and finds what it drives.
#[derive(Debug, Clone)]
pub struct Config {
    /// Folder of the conversations.
    pub data: PathBuf,
    /// Port of the page and of its API, on this machine only.
    pub port: u16,
    /// The user's home: folders are picked inside it.
    pub home: PathBuf,
    /// Finds the disks of Windows, where folders are picked too. It is given the home, which the tests put theirs beside.
    pub disks: fn(&Path) -> Vec<PathBuf>,
    /// Addresses of the model servers, like `http://127.0.0.1:8080/v1`. Empty to let the user say.
    pub servers: Vec<String>,
    /// Where they are when nobody says.
    pub usual: Vec<String>,
    /// The model that makes pictures, when its server does not say so. "" to let the user say.
    pub image_model: String,
    /// Folders where the agents that are programs of the user are looked for. Empty for none.
    pub path: Vec<PathBuf>,
    /// How many tokens a model holds, when its server does not say.
    pub context: Option<u64>,
}

impl Config {
    /// Reads `FENNEC_DATA`, `FENNEC_PORT`, `FENNEC_MODEL_URL`, `FENNEC_IMAGE_MODEL` and `FENNEC_CONTEXT`.
    pub fn from_env() -> Result<Self, String> {
        let home = std::env::home_dir().ok_or("no home directory")?;
        let text =
            |name: &str, default: &str| std::env::var(name).unwrap_or_else(|_| default.into());
        let path =
            |name: &str, default: PathBuf| std::env::var_os(name).map_or(default, PathBuf::from);
        let port = text("FENNEC_PORT", PORT);
        let context = std::env::var("FENNEC_CONTEXT").ok();
        let context = context.filter(|given| !given.is_empty()).map(|given| {
            let tokens = given.parse().ok().filter(|tokens| *tokens > 0);
            tokens.ok_or(format!("FENNEC_CONTEXT is not a number of tokens: {given}"))
        });
        Ok(Self {
            // Not `fennec`: the first Fennec kept its data there, which this one does not read.
            data: path("FENNEC_DATA", home.join(".local/share/new-fennec")),
            port: port
                .parse()
                .map_err(|_| format!("FENNEC_PORT is not a port: {port}"))?,
            servers: addresses(&text("FENNEC_MODEL_URL", "")),
            usual: addresses(USUAL),
            image_model: text("FENNEC_IMAGE_MODEL", ""),
            context: context.transpose()?,
            path: std::env::var_os("PATH")
                .iter()
                .flat_map(std::env::split_paths)
                // Where their installers put them, which a service does not have in its `PATH`.
                .chain([home.join(".local/bin")])
                .collect(),
            home,
            disks: |_| places::disks(),
        })
    }

    /// Where folders can be picked now.
    pub fn places(&self) -> error::Result<Places> {
        Places::new(&self.home, (self.disks)(&self.home))
    }
}

/// The addresses of a text, between spaces or commas.
fn addresses(text: &str) -> Vec<String> {
    let given = text.split([' ', ',']).filter(|one| !one.is_empty());
    given.map(Into::into).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_addresses_can_be_given() {
        assert_eq!(
            addresses("http://a/v1, http://b/v1"),
            ["http://a/v1", "http://b/v1"]
        );
        assert_eq!(addresses(USUAL).len(), 4);
        assert!(addresses(" ").is_empty());
    }
}

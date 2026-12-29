//! Settings, read once from the environment.

use std::path::PathBuf;
use std::str::FromStr;

use crate::engine::model::Model;

/// The engines there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// Ours.
    Own,
    /// The borrowed one.
    OpenCode,
}

impl FromStr for Which {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        match name {
            "own" => Ok(Self::Own),
            "opencode" => Ok(Self::OpenCode),
            _ => Err(format!("FENNEC_ENGINE is neither own nor opencode: {name}")),
        }
    }
}

/// Where Fennec keeps its data, listens, and finds what it drives.
#[derive(Debug, Clone)]
pub struct Config {
    /// Folder of the conversations.
    pub data: PathBuf,
    /// Port of the page and of its API, on this machine only.
    pub port: u16,
    /// The user's home: folders are picked inside it.
    pub home: PathBuf,
    /// The local model, when Hominfer does not say which ones there are.
    pub model: Model,
    /// Address of Hominfer, which loads the models.
    pub hominfer: String,
    /// What does the work.
    pub engine: Which,
    /// The borrowed engine.
    pub opencode: PathBuf,
}

impl Config {
    /// Reads `FENNEC_DATA`, `FENNEC_PORT`, `FENNEC_MODEL_URL`, `FENNEC_MODEL`, `FENNEC_HOMINFER`,
    /// `FENNEC_ENGINE` and `FENNEC_OPENCODE`.
    pub fn from_env() -> Result<Self, String> {
        let home = std::env::home_dir().ok_or("no home directory")?;
        let text =
            |name: &str, default: &str| std::env::var(name).unwrap_or_else(|_| default.into());
        let path =
            |name: &str, default: PathBuf| std::env::var_os(name).map_or(default, PathBuf::from);
        let port = text("FENNEC_PORT", "4780");
        Ok(Self {
            // Not `fennec`: the old Fennec, still in use, keeps its own data there.
            data: path("FENNEC_DATA", home.join(".local/share/new-fennec")),
            port: port
                .parse()
                .map_err(|_| format!("FENNEC_PORT is not a port: {port}"))?,
            model: Model {
                url: text("FENNEC_MODEL_URL", "http://127.0.0.1:8000/v1"),
                id: text("FENNEC_MODEL", "glimmer"),
            },
            hominfer: text("FENNEC_HOMINFER", "http://127.0.0.1:8090"),
            engine: text("FENNEC_ENGINE", "opencode").parse()?,
            opencode: path("FENNEC_OPENCODE", home.join(".opencode/bin/opencode")),
            home,
        })
    }
}

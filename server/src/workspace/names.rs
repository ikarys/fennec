//! Names that are never copied: secrets, and heavy folders anyone can rebuild.

/// Where the agent leaves pictures for the conversation: shown, never offered as a change.
pub const PICTURES: &str = fennec_core::handed::FOLDER;
/// Folders that a tool writes and can write again.
const HEAVY: [&str; 5] = [
    "node_modules",
    "target",
    "__pycache__",
    ".venv",
    ".worktrees",
];
/// Endings of files that hold keys.
const KEYS: [&str; 3] = [".pem", ".key", ".crt"];

/// A heavy folder.
pub fn heavy(name: &str) -> bool {
    HEAVY.contains(&name.to_lowercase().as_str())
}

/// A heavy folder, or a name that says it holds secrets.
pub fn skipped(name: &str) -> bool {
    heavy(name) || secret(name)
}

/// A name that says it holds secrets.
pub fn secret(name: &str) -> bool {
    let name = name.to_lowercase();
    name == ".env"
        || name.starts_with(".env.")
        || KEYS.iter().any(|ending| name.ends_with(ending))
        || name.contains("secret")
        || name.contains("credentials")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_and_heavy_folders_are_left_out() {
        for name in [
            ".env",
            ".ENV.local",
            "a.pem",
            "server.KEY",
            "x.crt",
            "my_Secrets.toml",
            "aws-credentials",
            "Target",
        ] {
            assert!(skipped(name), "{name}");
        }
        for name in ["env", ".envrc", "keyboard.rs", "a.keys", "src", ".git"] {
            assert!(!skipped(name), "{name}");
        }
        assert!(heavy("node_modules") && !heavy(".env"));
    }
}

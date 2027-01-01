//! The unit file of the service, as systemd reads it. No input or output here.

/// The unit that runs this binary with this `PATH`, at once and at each login.
///
/// The `PATH` is the one of the user's shell: the agent runs the tools of the user, which a bare session does not find.
pub fn text(binary: &str, path: &str) -> Result<String, String> {
    // systemd refuses them in the name of a program, escaped or not.
    if binary.contains(['"', '\'', '\\']) {
        return Err(format!(
            "systemd cannot run a program with a quote or a backslash in its path: {binary}"
        ));
    }
    let binary = quoted(binary)?;
    let path = quoted(&format!("PATH={path}"))?;
    Ok(format!(
        "[Unit]\nDescription=fennec\n\n\
         [Service]\nExecStart={binary} serve\nEnvironment={path}\nRestart=on-failure\n\n\
         [Install]\nWantedBy=default.target\n"
    ))
}

/// Whether a unit is one that Fennec wrote: the same lines, whatever the binary and the `PATH`.
pub fn is_ours(unit: &str) -> bool {
    let ours = text("/fennec", "/bin").unwrap_or_default();
    unit.lines().map(shape).eq(ours.lines().map(shape))
}

/// A line without what changes from one machine to another.
fn shape(line: &str) -> &str {
    let varies = [("ExecStart=\"", "\" serve"), ("Environment=\"PATH=", "\"")];
    let same = varies.iter().find(|(start, end)| {
        let value = line.strip_prefix(start).and_then(|l| l.strip_suffix(end));
        // A quote inside would be a second value, which the user added.
        value.is_some_and(|value| !value.contains('"'))
    });
    same.map_or(line, |(start, _)| start)
}

/// A value between quotes. Both come from the environment: a line break would add lines to what systemd runs.
///
/// `$` stays as it is: systemd expands it neither in `Environment=` nor in the name of the program.
fn quoted(value: &str) -> Result<String, String> {
    if value.contains(char::is_control) {
        return Err(format!(
            "a control character cannot go in a unit: {value:?}"
        ));
    }
    let escaped = value.replace('\\', r"\\").replace('"', "\\\"");
    Ok(format!("\"{}\"", escaped.replace('%', "%%")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_runs_the_binary_with_the_path_of_the_shell() {
        let unit = text("/home/me/.local/bin/fennec", "/usr/bin:/opt/x").unwrap();
        let wanted = r#"[Unit]
Description=fennec

[Service]
ExecStart="/home/me/.local/bin/fennec" serve
Environment="PATH=/usr/bin:/opt/x"
Restart=on-failure

[Install]
WantedBy=default.target
"#;
        assert_eq!(unit, wanted);
    }

    #[test]
    fn what_systemd_would_read_otherwise_is_escaped() {
        let unit = text("/my apps/100% $HOME/fennec", r#"/a b:/5%:/$x:/"q"\z"#).unwrap();
        assert!(unit.contains("ExecStart=\"/my apps/100%% $HOME/fennec\" serve\n"));
        assert!(unit.contains(r#"Environment="PATH=/a b:/5%%:/$x:/\"q\"\\z""#));
    }

    #[test]
    fn a_path_systemd_cannot_run_is_refused() {
        for binary in ["/it's/fennec", "/a\"b/fennec", "/a\\b/fennec"] {
            assert!(text(binary, "/bin").is_err(), "{binary}");
        }
    }

    #[test]
    fn a_path_cannot_add_a_line() {
        let hostile = "/bin\nExecStartPre=/tmp/evil";
        assert!(text(hostile, "/bin").is_err());
        assert!(text("/bin/fennec", hostile).is_err());
    }

    #[test]
    fn a_unit_the_user_changed_is_not_ours() {
        let unit = text("/a b/fennec", "/usr/bin:/c d").unwrap();
        assert!(is_ours(&unit));
        for (from, to) in [
            ("Restart=on-failure", "Restart=always"),
            ("Restart=", "Environment=FENNEC_PORT=5000\nRestart="),
            ("/c d\"", "/c d\" \"FENNEC_PORT=5000\""),
            ("\" serve", "\" --other \"x\" serve"),
            ("[Install]\n", "# mine\n[Install]\n"),
        ] {
            assert!(!is_ours(&unit.replace(from, to)), "{to}");
        }
        assert!(!is_ours(""));
    }
}

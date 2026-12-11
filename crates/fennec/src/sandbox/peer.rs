//! Recognises loopback TCP clients that are fennec sandboxed commands, so they are not treated
//! as the local human.

use std::net::SocketAddr;

#[cfg(any(target_os = "linux", test))]
use std::collections::{HashMap, HashSet};

/// True when the TCP client socket of `peer -> server` belongs to a sandbox or a host command
/// fennec launched.
#[cfg(target_os = "linux")]
pub fn is_sandboxed(peer: SocketAddr, server: SocketAddr) -> bool {
    let Some(processes) = crate::procfs::process_table() else {
        return false;
    };

    let host_roots = crate::sandbox::host_pids::roots();
    let my_pid = std::process::id();
    let mut roots = processes
        .iter()
        .filter(|process| process.ppid == my_pid && process.comm == "bwrap")
        .map(|process| process.pid)
        .collect::<Vec<_>>();

    if roots.is_empty() && host_roots.is_empty() {
        return false;
    }
    roots.extend_from_slice(&host_roots);

    let parents = processes
        .iter()
        .map(|process| (process.pid, process.ppid))
        .collect::<Vec<_>>();
    // A host command runs in its own process group, whose id is its pid: checking the group as
    // well catches a grandchild reparented to init once its parent exited.
    let mut checked = descendants(&roots, &parents);
    checked.extend(
        processes
            .iter()
            .filter(|process| host_roots.contains(&process.pgrp))
            .map(|process| process.pid),
    );

    let Some(inode) = socket_inode(peer, server) else {
        return false;
    };

    fd_has_inode(&checked, inode)
}

/// Non-Linux targets do not use this procfs check; macOS uses Seatbelt instead.
#[cfg(not(target_os = "linux"))]
pub fn is_sandboxed(_: SocketAddr, _: SocketAddr) -> bool {
    false
}

/// All pids in `roots` and every process that descends from them through `parents`.
#[cfg(any(target_os = "linux", test))]
fn descendants(roots: &[u32], parents: &[(u32, u32)]) -> HashSet<u32> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for (pid, ppid) in parents {
        children.entry(*ppid).or_default().push(*pid);
    }

    let mut seen: HashSet<u32> = roots.iter().copied().collect();
    let mut stack = roots.to_vec();

    while let Some(pid) = stack.pop() {
        if let Some(kids) = children.get(&pid) {
            for kid in kids {
                if seen.insert(*kid) {
                    stack.push(*kid);
                }
            }
        }
    }

    seen
}

/// The same endpoint, an IPv4 address and its IPv4-mapped IPv6 form being one.
#[cfg(target_os = "linux")]
fn same_addr(a: SocketAddr, b: SocketAddr) -> bool {
    a.port() == b.port() && a.ip().to_canonical() == b.ip().to_canonical()
}

#[cfg(target_os = "linux")]
fn socket_inode(peer: SocketAddr, server: SocketAddr) -> Option<u64> {
    // The table is generated on each read and costs with the machine's socket count: read only
    // the server's family (an IPv6 listener lists its IPv4-mapped clients in tcp6).
    let file = if server.is_ipv4() {
        "/proc/net/tcp"
    } else {
        "/proc/net/tcp6"
    };
    std::fs::read_to_string(file)
        .ok()?
        .lines()
        .filter_map(crate::procfs::parse_tcp_row)
        .find(|(local, remote, inode)| {
            *inode != 0 && same_addr(*local, peer) && same_addr(*remote, server)
        })
        .map(|(_, _, inode)| inode)
}

#[cfg(target_os = "linux")]
fn fd_has_inode(pids: &HashSet<u32>, inode: u64) -> bool {
    let target = format!("socket:[{inode}]");

    for pid in pids {
        let dir = format!("/proc/{pid}/fd");
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };

        for entry in entries.flatten() {
            let Ok(link) = std::fs::read_link(entry.path()) else {
                continue;
            };

            if link.to_string_lossy() == target {
                return true;
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    use crate::sandbox::Sandbox;
    #[cfg(target_os = "linux")]
    use crate::tools::run_command::process::{Execution, Launch, execute};
    #[cfg(target_os = "linux")]
    use std::net::{TcpListener, TcpStream};
    #[cfg(target_os = "linux")]
    use std::path::PathBuf;
    #[cfg(target_os = "linux")]
    use std::sync::atomic::AtomicBool;
    #[cfg(target_os = "linux")]
    use std::time::{Duration, Instant};

    /// Accepts the first client within `secs`: a client that never connects must fail the test,
    /// not hang it.
    #[cfg(target_os = "linux")]
    fn accept_within(listener: &TcpListener, secs: u64) -> TcpStream {
        listener.set_nonblocking(true).unwrap();
        let deadline = Instant::now() + Duration::from_secs(secs);
        loop {
            match listener.accept() {
                Ok((stream, _)) => return stream,
                Err(_) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                Err(error) => panic!("the client never connected: {error}"),
            }
        }
    }

    /// Runs `script` as a host command on its own thread, so the test can reach it while it runs.
    #[cfg(target_os = "linux")]
    fn host_command(
        dir: PathBuf,
        script: String,
    ) -> std::thread::JoinHandle<Result<Execution, String>> {
        std::thread::spawn(move || {
            execute(
                Launch {
                    command: &script,
                    workdir: &dir,
                    cwd: &dir,
                    sandbox: &Sandbox::Off,
                    env: &[],
                    host: true,
                },
                Duration::from_secs(10),
                &AtomicBool::new(false),
                &mut |_, _| {},
            )
        })
    }

    #[test]
    fn descendants_include_grandchildren_and_exclude_unrelated_pids() {
        let parents = vec![(1, 0), (2, 1), (3, 2), (9, 1), (8, 0)];

        let set = descendants(&[1], &parents);

        assert!(set.contains(&1));
        assert!(set.contains(&2));
        assert!(set.contains(&3));
        assert!(set.contains(&9));
        assert!(!set.contains(&8));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn e2e_a_sandboxed_client_is_recognised_and_the_test_process_is_not() {
        fn bwrap_available() -> bool {
            std::process::Command::new("bwrap")
                .arg("--version")
                .output()
                .is_ok_and(|out| out.status.success())
        }

        if !bwrap_available() {
            return;
        }

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let port = addr.port();

        let self_client = std::net::TcpStream::connect(addr).unwrap();
        let (self_stream, _) = listener.accept().unwrap();
        let self_peer = self_stream.peer_addr().unwrap();
        let self_server = self_stream.local_addr().unwrap();
        assert!(!is_sandboxed(self_peer, self_server));
        drop(self_stream);
        drop(self_client);

        let dir = crate::tools::test_support::temp_dir();

        let sandbox = crate::sandbox::Sandbox::On {
            network: true,
            hidden_dirs: vec![],
            hidden_files: vec![],
            writable: vec![],
            read_only: vec![],
            mounts: vec![],
        };

        let script = format!("bash -c 'exec 3<>/dev/tcp/127.0.0.1/{port}; sleep 5'");
        let mut child = sandbox.command(&script, &dir, &dir).spawn().unwrap();

        // A bwrap that cannot start (AppArmor) must fail the test, not hang it.
        let stream = accept_within(&listener, 10);
        let peer = stream.peer_addr().unwrap();
        let server = stream.local_addr().unwrap();
        assert!(is_sandboxed(peer, server));

        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn e2e_a_host_command_client_is_recognised() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        let dir = crate::tools::test_support::temp_dir();
        let script = format!("bash -c 'exec 3<>/dev/tcp/127.0.0.1/{port}; sleep 2'");

        let running = host_command(dir, script);

        let stream = accept_within(&listener, 10);
        let peer = stream.peer_addr().unwrap();
        let server = stream.local_addr().unwrap();
        assert!(is_sandboxed(peer, server));

        drop(stream);
        assert!(running.join().unwrap().is_ok());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn e2e_a_reparented_host_grandchild_is_recognised() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        let dir = crate::tools::test_support::temp_dir();
        let script = format!(
            "bash -c '( (sleep 0.3; exec 3<>/dev/tcp/127.0.0.1/{port}; sleep 2) & ); sleep 2'"
        );

        let running = host_command(dir, script);

        let stream = accept_within(&listener, 10);
        let peer = stream.peer_addr().unwrap();
        let server = stream.local_addr().unwrap();
        assert!(is_sandboxed(peer, server));

        drop(stream);
        assert!(running.join().unwrap().is_ok());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_group_is_killed_when_the_host_command_exits() {
        let dir = crate::tools::test_support::temp_dir();
        let started = Instant::now();
        let execution = execute(
            Launch {
                command: "sleep 30 & echo $!",
                workdir: &dir,
                cwd: &dir,
                sandbox: &Sandbox::Off,
                env: &[],
                host: true,
            },
            Duration::from_secs(30),
            &AtomicBool::new(false),
            &mut |_, _| {},
        )
        .unwrap();

        assert!(started.elapsed() < Duration::from_secs(10));

        let pid: u32 = execution.stdout.trim().parse().unwrap();
        let gone = || !std::path::Path::new(&format!("/proc/{pid}")).exists();
        let deadline = Instant::now() + Duration::from_secs(2);
        while !gone() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(gone(), "the host command's group outlived it: pid {pid}");
    }
}

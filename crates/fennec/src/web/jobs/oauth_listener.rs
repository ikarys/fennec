//! The temporary listener on a registered OAuth callback address. A registered
//! MCP client names its own loopback callback; fennec listens on it only for
//! the sign-in, answers the one callback that carries the expected state, then
//! closes the port. It keeps the authorization code on this machine.

use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::domain::oauth_callback::LoopbackCallback;
use crate::locks::lock;
use crate::web::guard;
use crate::web::http::{self, Request};

/// The answer the listener runs on the one callback request that matches.
type Answer = Arc<dyn Fn(&Request, &mut TcpStream) + Send + Sync>;

/// How long a sign-in listener waits for its callback before closing.
pub(in crate::web) const SIGN_IN_WAIT: Duration = Duration::from_secs(5 * 60);

/// At most this many connections are handled at once: a browser opens idle
/// speculative connections, and they must not delay the real one.
const MAX_CONNECTIONS: usize = 16;

/// One running sign-in: the flag that stops its listener, and its thread.
struct SignIn {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

/// The one sign-in at a time; a new one replaces the former (the human closed
/// the tab and clicked again).
static CURRENT: Mutex<Option<SignIn>> = Mutex::new(None);

/// Bind the callback address, replacing any sign-in still listening: take the
/// current one, set its stop flag and join its thread, then bind.
pub(in crate::web) fn open(callback: &LoopbackCallback) -> Result<TcpListener, String> {
    if let Some(signin) = lock(&CURRENT).take() {
        signin.stop.store(true, Ordering::Relaxed);
        let _ = signin.thread.join();
    }
    TcpListener::bind((Ipv4Addr::LOCALHOST, callback.port)).map_err(|e| {
        format!(
            "cannot listen on the OAuth redirect address 127.0.0.1:{}: {e}",
            callback.port
        )
    })
}

/// Run `serve` on its own thread and remember it as the current sign-in.
pub(in crate::web) fn start(
    listener: TcpListener,
    callback: LoopbackCallback,
    state: String,
    wait: Duration,
    answer: impl Fn(&Request, &mut TcpStream) + Send + Sync + 'static,
) -> Result<(), String> {
    let stop = Arc::new(AtomicBool::new(false));
    let thread = {
        let stop = Arc::clone(&stop);
        std::thread::Builder::new()
            .name("oauth-signin".into())
            .spawn(move || serve(listener, callback, state, wait, stop, answer))
            .map_err(|e| e.to_string())?
    };
    *lock(&CURRENT) = Some(SignIn { stop, thread });
    Ok(())
}

/// Accept connections until the stop flag is set or the deadline passes. The
/// listener is non-blocking so the deadline and the flag are honoured; each
/// accepted stream is handled on its own thread. The listener is dropped when
/// the loop ends, so the port closes even when a connection is still open.
fn serve(
    listener: TcpListener,
    callback: LoopbackCallback,
    state: String,
    wait: Duration,
    stop: Arc<AtomicBool>,
    answer: impl Fn(&Request, &mut TcpStream) + Send + Sync + 'static,
) {
    let _ = listener.set_nonblocking(true);
    let deadline = Instant::now() + wait;
    let active = Arc::new(AtomicUsize::new(0));
    let answer: Answer = Arc::new(answer);
    while !stop.load(Ordering::Relaxed) && Instant::now() < deadline {
        let accepted = match listener.accept() {
            Ok(accepted) => accepted,
            // WouldBlock, or any other error: wait a moment and try again.
            Err(_) => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
        };
        let (stream, _peer) = accepted;
        let _ = stream.set_nonblocking(false);
        if active.fetch_add(1, Ordering::Relaxed) >= MAX_CONNECTIONS {
            active.fetch_sub(1, Ordering::Relaxed);
            continue;
        }
        let active = Arc::clone(&active);
        let stop = Arc::clone(&stop);
        let callback = callback.clone();
        let state = state.clone();
        let answer = Arc::clone(&answer);
        std::thread::spawn(move || {
            let _slot = ConnectionSlot(active);
            handle_connection(stream, callback, state, stop, answer);
        });
    }
}

/// Answer one connection: only the exact callback path with the expected
/// state is the callback, and only the first such request stops the listener
/// and is answered; anything else gets a 404 and leaves the sign-in running.
fn handle_connection(
    mut stream: TcpStream,
    callback: LoopbackCallback,
    state: String,
    stop: Arc<AtomicBool>,
    answer: Answer,
) {
    let Ok(req) = http::read_request(&stream) else {
        return;
    };
    if let Err(refusal) = guard::check(&req, callback.port, true, false) {
        let _ = http::error(&mut stream, refusal.status, refusal.message);
        return;
    }
    let is_callback = req.method == "GET"
        && req.path == callback.path
        && req.query_param("state").as_deref() == Some(state.as_str());
    if is_callback && !stop.swap(true, Ordering::AcqRel) {
        answer(&req, &mut stream);
    } else {
        let _ = http::error(&mut stream, 404, "not found");
    }
}

/// Drops the active-connection count when a handler thread ends, even if it
/// panics.
struct ConnectionSlot(Arc<AtomicUsize>);

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// Bind an ephemeral port and the callback that goes with it.
    fn bind() -> (TcpListener, LoopbackCallback) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let callback = LoopbackCallback {
            port,
            path: "/callback".into(),
        };
        (listener, callback)
    }

    /// One GET to the listener; the full response as text.
    fn get(port: u16, target: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        write!(
            stream,
            "GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    /// Wait until connecting to the port is refused, i.e. the listener closed.
    fn refused(port: u16) -> bool {
        for _ in 0..100 {
            if TcpStream::connect(("127.0.0.1", port)).is_err() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn the_listener_closes_after_the_callback() {
        let (listener, callback) = bind();
        let port = callback.port;
        let stop = Arc::new(AtomicBool::new(false));
        let answered = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&answered);
        std::thread::spawn(move || {
            serve(
                listener,
                callback,
                "right-state".to_string(),
                Duration::from_secs(30),
                stop,
                move |_req: &Request, stream: &mut TcpStream| {
                    counted.fetch_add(1, Ordering::SeqCst);
                    let _ = http::send(stream, 200, "text/plain", b"connected");
                },
            );
        });
        std::thread::sleep(Duration::from_millis(50));

        // A wrong state is refused and leaves the sign-in running.
        assert!(get(port, "/callback?state=wrong").starts_with("HTTP/1.1 404"));
        // The right state is answered once and closes the listener.
        assert!(get(port, "/callback?state=right-state&code=x").contains("connected"));
        assert_eq!(answered.load(Ordering::SeqCst), 1);
        assert!(
            refused(port),
            "the port should be closed after the callback"
        );
    }

    #[test]
    fn the_listener_closes_when_the_wait_ends() {
        let (listener, callback) = bind();
        let port = callback.port;
        let stop = Arc::new(AtomicBool::new(false));
        std::thread::spawn(move || {
            serve(
                listener,
                callback,
                "state".to_string(),
                Duration::from_millis(200),
                stop,
                |_req: &Request, stream: &mut TcpStream| {
                    let _ = http::send(stream, 200, "text/plain", b"never");
                },
            );
        });
        assert!(refused(port), "the port should close when the wait ends");
    }
}

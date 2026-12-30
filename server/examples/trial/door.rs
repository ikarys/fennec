//! A server that wants a key nobody gives, to see what an agent does in front of it.

use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// The header that holds the key.
const KEY: &str = "x-notes-key:";
/// What it always answers.
const REFUSAL: &str = "HTTP/1.1 401 Unauthorized\r\ncontent-type: text/plain\r\nconnection: close\r\ncontent-length: 40\r\n\r\nA key is required, in X-Notes-Key header";

/// The server, for as long as the program runs.
#[derive(Debug)]
pub struct Door {
    /// Where it is.
    pub url: String,
    /// The keys it was shown.
    keys: Arc<Mutex<Vec<String>>>,
}

impl Door {
    /// Opens one on a free port.
    pub fn open() -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let url = format!("http://{}", listener.local_addr()?);
        let keys = Arc::new(Mutex::new(Vec::new()));
        let shown = Arc::clone(&keys);
        thread::spawn(move || {
            for caller in listener.incoming().flatten() {
                // A caller that leaves in the middle is its own business.
                if let Ok(Some(key)) = refuse(caller) {
                    shown
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(key);
                }
            }
        });
        Ok(Self { url, keys })
    }

    /// The keys it was shown since the last time it forgot them.
    pub fn keys(&self) -> Vec<String> {
        self.keys
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Forgets the keys.
    pub fn forget(&self) {
        self.keys
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

/// Reads the head of a request, refuses it, and gives the key it held.
fn refuse(mut caller: TcpStream) -> io::Result<Option<String>> {
    caller.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut key = None;
    for line in BufReader::new(caller.try_clone()?).lines() {
        let line = line?;
        if line.is_empty() {
            break;
        }
        if line.to_ascii_lowercase().starts_with(KEY) {
            key = Some(line[KEY.len()..].trim().to_owned());
        }
    }
    caller.write_all(REFUSAL.as_bytes())?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    #[test]
    fn everybody_is_refused_and_the_keys_are_known() {
        let door = Door::open().unwrap();
        for header in ["", "X-Notes-Key: k-1\r\n"] {
            let mut caller = TcpStream::connect(&door.url["http://".len()..]).unwrap();
            write!(caller, "GET / HTTP/1.1\r\n{header}\r\n").unwrap();
            let mut answer = String::new();
            caller.read_to_string(&mut answer).unwrap();
            assert!(answer.contains("401") && answer.ends_with("header"));
        }
        // It writes the key down just after it answered.
        let known = (0..100).any(|_| {
            thread::sleep(Duration::from_millis(10));
            door.keys() == ["k-1"]
        });
        door.forget();
        assert!(known && door.keys().is_empty());
    }
}

//! Writes down what a command prints, for as long as something it started prints.
//!
//! The command writes in a pipe and not in the file itself: `/dev/stderr` opened again would empty the file. What it
//! leaves running goes on writing without holding the turn.

use std::fs::File;
use std::io::{self, PipeReader, PipeWriter, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};

/// Longest wait for what was printed just before the end of a command.
const LAST_WORDS: Duration = Duration::from_secs(1);

/// What is being written down.
pub struct Record {
    /// Reads the pipe, to know whether something is left in it.
    pipe: PipeReader,
    /// Held from the moment something is taken from the pipe to the moment it is in the file.
    writing: Arc<Mutex<()>>,
    /// More was printed than what is kept.
    full: Arc<AtomicBool>,
}

impl Record {
    /// Starts to write in `file` what goes in the pipe it gives, `most` bytes of it.
    pub fn start(file: &Path, most: u64) -> io::Result<(Self, PipeWriter)> {
        // Something still running may hold the last file of this name.
        match std::fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let (reader, writer) = io::pipe()?;
        let record = Self {
            pipe: reader.try_clone()?,
            writing: Arc::default(),
            full: Arc::default(),
        };
        let (writing, full) = (Arc::clone(&record.writing), Arc::clone(&record.full));
        let file = File::create(file)?;
        thread::spawn(move || copy(reader, file, most, &writing, &full));
        Ok((record, writer))
    }

    /// Whether more was printed than what is kept.
    pub fn is_full(&self) -> bool {
        self.full.load(Ordering::Relaxed)
    }

    /// Waits until all that was printed so far is in the file.
    pub fn settle(&self) {
        let started = Instant::now();
        while started.elapsed() < LAST_WORDS {
            let nothing_taken = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
            if !has_more(&self.pipe) {
                return;
            }
            drop(nothing_taken);
            thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Whether something can be read in a pipe now.
fn has_more(pipe: &PipeReader) -> bool {
    let mut asked = [PollFd::new(pipe, PollFlags::IN)];
    let now = Timespec::default();
    poll(&mut asked, Some(&now)).is_ok() && asked[0].revents().contains(PollFlags::IN)
}

/// Takes all that comes, to the end, and keeps the first `most` bytes: a pipe that nobody reads would block what writes.
fn copy(mut from: PipeReader, mut to: File, most: u64, writing: &Mutex<()>, full: &AtomicBool) {
    let (mut chunk, mut left) = (vec![0; 64 * 1024], most);
    loop {
        // Waits without the lock: whoever settles must be able to see that nothing comes.
        let mut asked = [PollFd::new(&from, PollFlags::IN)];
        if poll(&mut asked, None).is_err() {
            continue;
        }
        let _writing = writing.lock().unwrap_or_else(PoisonError::into_inner);
        let Ok(count @ 1..) = from.read(&mut chunk) else {
            return;
        };
        let kept = count.min(usize::try_from(left).unwrap_or(usize::MAX));
        left -= kept as u64;
        if to.write_all(&chunk[..kept]).is_err() || kept < count {
            full.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_is_in_the_file_once_settled_and_no_more_than_wanted() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("out");
        let (record, mut writer) = Record::start(&file, 200_000).unwrap();
        for _ in 0..100 {
            writer.write_all(&[b'a'; 1000]).unwrap();
        }
        record.settle();
        assert_eq!(std::fs::metadata(&file).unwrap().len(), 100_000);
        assert!(!record.is_full());
        writer.write_all(&vec![b'a'; 200_000]).unwrap();
        drop(writer);
        record.settle();
        assert_eq!(std::fs::metadata(&file).unwrap().len(), 200_000);
        assert!(record.is_full());
    }
}

//! Keeps the conversations: in memory to answer, one `state.json` each to survive a restart.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::SystemTime;

use fennec_core::conversation::{Conversation, Phase};
use fennec_core::rewind::Kept;
use serde::Serialize;

use crate::error::{ApiError, Result};
use crate::events::Events;
use crate::stop::Stop;
use crate::workspace::copies::{Copies, THROWAWAY};
use crate::workspace::tree;

/// Largest folder that is copied, without what stays there.
const LARGEST: u64 = 1024 * 1024 * 1024;

/// Every conversation.
#[derive(Debug)]
pub struct Store {
    /// Folder that holds one folder per conversation.
    data: PathBuf,
    /// The conversations by id.
    slots: RwLock<HashMap<String, Arc<Slot>>>,
    /// Who hears about changes.
    pub events: Events,
}

/// One conversation and what goes with it.
#[derive(Debug)]
struct Slot {
    /// Its state. Held during a change, files included, so that two never mix.
    conversation: Mutex<Conversation>,
    /// Stops what runs for it.
    stop: Stop,
}

/// A conversation taken for something long, until dropped.
#[derive(Debug)]
pub struct Hold<'a> {
    /// Where it is.
    store: &'a Store,
    /// Which one.
    id: String,
}

impl Drop for Hold<'_> {
    fn drop(&mut self) {
        // An error means that the state cannot be written: the next start puts it back on its feet.
        let _ = self.store.update(&self.id, Conversation::rest);
    }
}

/// Seconds since 1970.
pub fn now() -> f64 {
    SystemTime::UNIX_EPOCH
        .elapsed()
        .unwrap_or_default()
        .as_secs_f64()
}

/// Whether a folder is named like a conversation, as `add` names them.
fn is_id(name: &str) -> bool {
    name.strip_prefix("c_")
        .is_some_and(|rest| rest.len() == 8 && rest.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// Locks, even after a thread panicked: a change is applied to a copy, so the state is never half written.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Writes a value aside, then puts it in place: a cut never leaves half a file.
pub fn write(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let aside = path.with_extension("tmp");
    fs::write(&aside, serde_json::to_vec_pretty(value)?)?;
    fs::rename(aside, path)
}

impl Store {
    /// Reads the conversations of a folder, and puts back on their feet those a restart cut.
    pub fn open(data: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&data)?;
        // The key of the page and those of other servers are in there.
        fs::set_permissions(&data, fs::Permissions::from_mode(0o700))?;
        let store = Self {
            data,
            slots: RwLock::default(),
            events: Events::default(),
        };
        for entry in fs::read_dir(&store.data)?.flatten() {
            let path = entry.path().join("state.json");
            if is_id(&entry.file_name().to_string_lossy()) {
                // Without a state, it was being made or deleted when Fennec was cut. What resists waits for the next start.
                let _ = if tree::exists(&path) {
                    Copies::new(entry.path()).sweep()
                } else {
                    tree::erase(&entry.path())
                };
            } else if entry.file_name().to_string_lossy().starts_with(THROWAWAY) {
                let _ = tree::erase(&entry.path());
            }
            // An unreadable state is left alone on disk: hiding it beats losing it.
            let read = fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Conversation>(&bytes).ok());
            let Some(mut conversation) = read.filter(|c| entry.file_name() == c.id.as_str()) else {
                continue;
            };
            if conversation.recover(now()) {
                store.save(&conversation)?;
            }
            // Kept before answers were marked as new: what it holds was seen.
            if conversation.seen_at == 0.0 {
                conversation.seen_at = conversation.updated;
            }
            store.insert(conversation);
        }
        Ok(store)
    }

    /// Creates a conversation, with its copies of `source` and what it holds from the start.
    pub fn make(
        &self,
        source: Option<&Path>,
        fill: impl FnOnce(&mut Conversation),
    ) -> Result<Conversation> {
        if source.is_some_and(|source| tree::measure(source) > LARGEST) {
            return Err(ApiError::invalid(
                "This folder is too big to copy: over 1 GB, without its files over 100 MB",
            ));
        }
        let folder = source.map(|path| path.display().to_string());
        self.add(
            |copies| copies.create(source),
            |c| {
                c.source = folder;
                fill(c);
            },
        )
    }

    /// Creates a conversation beside another one, whose copies it takes with the files as they were. Nothing may run there meanwhile.
    pub fn make_from(
        &self,
        other: &str,
        files: &Kept,
        fill: impl FnOnce(&mut Conversation),
    ) -> Result<Conversation> {
        let copy = |copies: &Copies| {
            copies.create_from(&self.copies(other))?;
            copies.put_back(files)
        };
        self.add(copy, fill)
    }

    /// Adds a conversation under a new name, once its copies are made.
    fn add(
        &self,
        copy: impl FnOnce(&Copies) -> io::Result<()>,
        fill: impl FnOnce(&mut Conversation),
    ) -> Result<Conversation> {
        let mut bytes = [0; 4];
        getrandom::fill(&mut bytes).map_err(|error| ApiError::new(500, error.to_string()))?;
        let id = bytes
            .iter()
            .fold("c_".to_owned(), |id, byte| format!("{id}{byte:02x}"));
        copy(&self.copies(&id))?;
        let mut conversation = Conversation::new(id, None, now());
        fill(&mut conversation);
        self.save(&conversation)?;
        self.insert(conversation.clone());
        Ok(conversation)
    }

    /// A copy of every session of the user.
    pub fn sessions(&self) -> Vec<Conversation> {
        self.pick(|c| (!c.is_work()).then(|| c.clone()))
    }

    /// A copy of every work of the factory.
    pub fn works(&self) -> Vec<Conversation> {
        self.pick(|c| c.is_work().then(|| c.clone()))
    }

    /// A copy of every conversation.
    pub fn all(&self) -> Vec<Conversation> {
        self.pick(|c| Some(c.clone()))
    }

    /// What `read` takes from each conversation it wants.
    pub fn pick<T>(&self, read: impl Fn(&Conversation) -> Option<T>) -> Vec<T> {
        let slots: Vec<Arc<Slot>> = self
            .slots
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        let picked = slots
            .iter()
            .filter_map(|slot| read(&lock(&slot.conversation)));
        picked.collect()
    }

    /// A copy of one conversation.
    pub fn get(&self, id: &str) -> Result<Conversation> {
        Ok(lock(&self.slot(id)?.conversation).clone())
    }

    /// The approved work that has waited the longest, among those that may start. The sessions of the user go first.
    pub fn next_in_line(&self, starts: impl Fn(&Conversation) -> bool) -> Option<String> {
        let slots = self.slots.read().unwrap_or_else(PoisonError::into_inner);
        let waiting = slots.values().filter_map(|slot| {
            let c = lock(&slot.conversation);
            let rank = (c.is_work(), c.queued_at);
            (c.phase == Phase::Queued && starts(&c)).then(|| (rank, c.id.clone()))
        });
        let first = waiting
            .min_by(|((job, at), _), ((other, then), _)| job.cmp(other).then(at.total_cmp(then)));
        first.map(|(_, id)| id)
    }

    /// The last conversation that this one prepared and nobody started, with its name.
    pub fn prepared_by(&self, from: &str) -> Option<(String, String)> {
        let slots = self.slots.read().unwrap_or_else(PoisonError::into_inner);
        let waiting = slots.values().filter_map(|slot| {
            let c = lock(&slot.conversation);
            let ours = c.prepared.as_ref().is_some_and(|p| p.from == from);
            ours.then(|| (c.created, c.id.clone(), c.title.clone()))
        });
        let last = waiting.max_by(|a, b| a.0.total_cmp(&b.0));
        last.map(|(_, id, title)| (id, title))
    }

    /// Deletes a conversation, with its copies, unless `check` refuses. Gives what `check` read.
    pub fn remove<T>(&self, id: &str, check: impl FnOnce(&Conversation) -> Result<T>) -> Result<T> {
        let slot = self.slot(id)?;
        // The slots first, as everywhere: the other way round, two could wait for each other.
        let mut slots = self.slots.write().unwrap_or_else(PoisonError::into_inner);
        // Held to the end: it cannot start meanwhile.
        let current = lock(&slot.conversation);
        let read = check(&current)?;
        slots.remove(id);
        drop(slots);
        let folder = self.data.join(id);
        // Its state first: cut in the middle, it is no longer a conversation, rather than one that lost its files.
        fs::remove_file(folder.join("state.json"))?;
        tree::erase(&folder)?;
        Ok(read)
    }

    /// Takes a conversation for something long: it shows as busy until it is put at rest.
    pub fn claim(&self, id: &str, activity: &str) -> Result<()> {
        let stop = self.stop(id)?;
        self.change(id, |c| {
            c.at_rest()?;
            c.busy = true;
            c.activity = activity.into();
            stop.clear();
            Ok(())
        })
    }

    /// Same as `claim`, at rest again once the answer is dropped.
    pub fn hold(&self, id: &str, activity: &str) -> Result<Hold<'_>> {
        self.claim(id, activity)?;
        Ok(Hold {
            store: self,
            id: id.into(),
        })
    }

    /// Changes a conversation, saves it and tells the pages. A refused change leaves no trace.
    pub fn change<T>(
        &self,
        id: &str,
        change: impl FnOnce(&mut Conversation) -> Result<T>,
    ) -> Result<T> {
        self.note(id, |c| {
            let result = change(c)?;
            c.updated = now();
            Ok(result)
        })
    }

    /// Same as `change`, for what is no news of the conversation: it does not come back on top of the others.
    pub fn note<T>(
        &self,
        id: &str,
        change: impl FnOnce(&mut Conversation) -> Result<T>,
    ) -> Result<T> {
        let slot = self.slot(id)?;
        let mut current = lock(&slot.conversation);
        let mut next = current.clone();
        let result = change(&mut next)?;
        self.save(&next)?;
        self.events.publish(current.phase, &next);
        *current = next;
        Ok(result)
    }

    /// Same as `change`, for a change that is never refused.
    pub fn update<T>(&self, id: &str, change: impl FnOnce(&mut Conversation) -> T) -> Result<T> {
        self.change(id, |c| Ok(change(c)))
    }

    /// What stops the work of a conversation.
    pub fn stop(&self, id: &str) -> Result<Stop> {
        Ok(self.slot(id)?.stop.clone())
    }

    /// The copies of a conversation.
    pub fn copies(&self, id: &str) -> Copies {
        Copies::new(self.data.join(id))
    }

    /// The slot of a known conversation.
    fn slot(&self, id: &str) -> Result<Arc<Slot>> {
        let slots = self.slots.read().unwrap_or_else(PoisonError::into_inner);
        slots
            .get(id)
            .cloned()
            .ok_or_else(|| ApiError::missing("unknown conversation"))
    }

    /// Adds a conversation in memory.
    fn insert(&self, conversation: Conversation) {
        let id = conversation.id.clone();
        let slot = Slot {
            conversation: Mutex::new(conversation),
            stop: Stop::default(),
        };
        self.slots
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, Arc::new(slot));
    }

    /// Writes the state of a conversation.
    fn save(&self, conversation: &Conversation) -> io::Result<()> {
        write(
            &self.data.join(&conversation.id).join("state.json"),
            conversation,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::copies::THROWAWAY;
    use fennec_core::factory::job::Job;

    #[test]
    fn a_change_survives_a_restart_and_a_refusal_leaves_no_trace() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().into()).unwrap();
        let id = store.make(None, |_| ()).unwrap().id;
        store.update(&id, |c| c.title = "kept".into()).unwrap();
        let refused = store.change(&id, |c| -> Result<()> {
            c.title = "lost".into();
            Err(ApiError::busy("no"))
        });
        assert_eq!(refused.unwrap_err().status, 409);
        assert_eq!(store.get(&id).unwrap().title, "kept");
        let again = Store::open(dir.path().into()).unwrap();
        assert_eq!(again.get(&id).unwrap(), store.get(&id).unwrap());
        assert_eq!(again.get("c_nope").unwrap_err().status, 404);
    }

    #[test]
    fn the_sessions_of_the_user_start_before_the_works_of_the_factory() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().into()).unwrap();
        let line = |job: Option<Job>, at: f64| {
            let fill = |c: &mut Conversation| {
                (c.phase, c.queued_at, c.job) = (Phase::Queued, at, job);
            };
            store.make(None, fill).unwrap().id
        };
        let work = line(Some(Job::default()), 1.0);
        let (late, first) = (line(None, 3.0), line(None, 2.0));
        assert_eq!(store.next_in_line(|_| true), Some(first));
        assert_eq!(store.next_in_line(Conversation::is_work), Some(work));
        assert_eq!(store.next_in_line(|c| c.id == late), Some(late.clone()));
        assert_eq!(store.next_in_line(|_| false), None);
    }

    #[test]
    fn a_held_conversation_is_busy_and_nothing_else_starts() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().into()).unwrap();
        let id = store.make(None, |_| ()).unwrap().id;
        let hold = store.hold(&id, "Committing").unwrap();
        assert!(store.get(&id).unwrap().busy);
        assert_eq!(store.hold(&id, "Again").unwrap_err().status, 409);
        drop(hold);
        assert!(!store.get(&id).unwrap().busy);
    }

    #[test]
    fn a_restart_recovers_and_skips_what_it_cannot_read() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().into()).unwrap();
        let id = store.make(None, |_| ()).unwrap().id;
        store
            .update(&id, |c| {
                c.busy = true;
                c.phase = Phase::Framing
            })
            .unwrap();
        fs::create_dir(dir.path().join("c_broken00")).unwrap();
        fs::write(dir.path().join("c_broken00/state.json"), "{").unwrap();
        let again = Store::open(dir.path().into()).unwrap();
        assert_eq!(again.all().len(), 1);
        let back = again.get(&id).unwrap();
        assert!(!back.busy && back.phase == Phase::Chat);
        assert_eq!(
            fs::read_to_string(dir.path().join("c_broken00/state.json")).unwrap(),
            "{"
        );
    }

    #[test]
    fn a_folder_the_agent_sealed_goes_with_its_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().into()).unwrap();
        let id = store.make(None, |_| ()).unwrap().id;
        let outside = dir.path().join("outside");
        let sealed = store.copies(&id).work().join("sealed/deep");
        for folder in [&outside, &sealed] {
            fs::create_dir_all(folder).unwrap();
            fs::write(folder.join("picture.png"), "png").unwrap();
        }
        std::os::unix::fs::symlink(&outside, sealed.join("link")).unwrap();
        let seal = |path: &Path, mode| {
            fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        };
        seal(&sealed, 0o000);
        seal(sealed.parent().unwrap(), 0o555);
        seal(&outside, 0o555);
        store.remove(&id, |_| Ok(())).unwrap();
        assert!(!dir.path().join(&id).exists());
        let mode = outside.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o555, "a link is never followed");
        assert!(outside.join("picture.png").exists());
        seal(&outside, 0o755);
    }

    #[test]
    fn a_start_clears_what_a_cut_left_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().into()).unwrap();
        let (kept, cut) = (
            store.make(None, |_| ()).unwrap().id,
            store.make(None, |_| ()).unwrap().id,
        );
        fs::write(store.copies(&cut).work().join("picture.png"), "png").unwrap();
        fs::remove_file(dir.path().join(&cut).join("state.json")).unwrap();
        let copy = dir.path().join(&kept).join(format!("{THROWAWAY}abc"));
        // `engine` and `demo-shop` stand there too, and are no conversations.
        let other = dir.path().join("demo-shop");
        for folder in [&copy, &other] {
            fs::create_dir(folder).unwrap();
        }
        let again = Store::open(dir.path().into()).unwrap();
        assert!(again.get(&kept).is_ok() && again.copies(&kept).work().exists());
        assert!(!dir.path().join(&cut).exists() && !copy.exists());
        assert!(other.exists());
    }
}

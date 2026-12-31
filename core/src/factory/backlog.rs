//! What the user wants done, written once, and the conversation each task was given to. Where it stands is read from there.

use serde::{Deserialize, Serialize};

use crate::conversation::Refused;
use crate::text::shorten;

/// The most characters a title keeps.
const TITLE_WIDTH: usize = 160;

/// There is no such task any more.
const GONE: Refused = Refused("this task is no longer there");
/// Nobody works on what is done.
const DONE: Refused = Refused("this task is done: untick it first");

/// A task the user wants done.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Todo {
    /// Its id, never used twice.
    pub id: String,
    /// What it is, in one line.
    pub title: String,
    /// More about it, "" for none.
    pub note: String,
    /// Its project folder, "" for none.
    pub project: String,
    /// The conversation it was given to, "" for none.
    pub link: String,
    /// When it was written.
    pub made: f64,
    /// When it was ticked done, 0 for not done.
    pub done: f64,
}

/// The tasks, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Backlog {
    /// The tasks, oldest first.
    pub todos: Vec<Todo>,
    /// How many tasks were ever made: an id is never used twice.
    made: usize,
}

/// What a change of a task sets. `None` leaves it as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rewrite {
    /// The new title, `None` to keep it.
    pub title: Option<String>,
    /// The new note, `None` to keep it.
    pub note: Option<String>,
    /// The new project, `None` to keep it.
    pub project: Option<String>,
}

impl Todo {
    /// Whether it is ticked done.
    pub fn is_done(&self) -> bool {
        self.done > 0.0
    }

    /// What whoever takes it reads: the title, then the note.
    pub fn said(&self) -> String {
        if self.note.is_empty() {
            self.title.clone()
        } else {
            format!("{}\n\n{}", self.title, self.note)
        }
    }
}

impl Backlog {
    /// The task with this id.
    pub fn todo(&self, id: &str) -> Result<&Todo, Refused> {
        self.todos.iter().find(|todo| todo.id == id).ok_or(GONE)
    }

    /// The task with this id, unless it is done.
    pub fn open(&self, id: &str) -> Result<&Todo, Refused> {
        let todo = self.todo(id)?;
        if todo.is_done() { Err(DONE) } else { Ok(todo) }
    }

    /// The task with this id, to change.
    fn todo_mut(&mut self, id: &str) -> Result<&mut Todo, Refused> {
        self.todos.iter_mut().find(|todo| todo.id == id).ok_or(GONE)
    }

    /// Adds a task from its text: the first line is the title, the rest the note.
    pub fn add(&mut self, text: &str, project: &str, now: f64) -> Result<String, Refused> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(Refused("Write the task first"));
        }
        // Trimmed: its first line is never empty.
        let (first, rest) = trimmed.split_once('\n').unwrap_or((trimmed, ""));
        let title = shorten(first, TITLE_WIDTH);
        // What does not fit in the title is not lost.
        let cut = first.trim().chars().count() > TITLE_WIDTH;
        let note = if cut { trimmed } else { rest.trim() }.to_owned();
        self.made += 1;
        let id = format!("t{}", self.made);
        self.todos.push(Todo {
            id: id.clone(),
            title,
            note,
            project: project.to_owned(),
            link: String::new(),
            made: now,
            done: 0.0,
        });
        Ok(id)
    }

    /// Changes a task.
    pub fn change(&mut self, id: &str, rewrite: Rewrite) -> Result<(), Refused> {
        let todo = self.todo_mut(id)?;
        if let Some(title) = rewrite.title {
            let title = shorten(&title, TITLE_WIDTH);
            if title.is_empty() {
                return Err(Refused("A task needs a title"));
            }
            todo.title = title;
        }
        if let Some(note) = rewrite.note {
            todo.note = note.trim().to_owned();
        }
        if let Some(project) = rewrite.project {
            todo.project = project;
        }
        Ok(())
    }

    /// Gives a task to a conversation, which takes the place of the one before.
    pub fn link(&mut self, id: &str, to: &str) -> Result<(), Refused> {
        self.open(id)?;
        self.todo_mut(id)?.link = to.to_owned();
        Ok(())
    }

    /// Ticks a task, or unticks it. Ticking one already done keeps its date.
    pub fn tick(&mut self, id: &str, on: bool, now: f64) -> Result<(), Refused> {
        let todo = self.todo_mut(id)?;
        if !on {
            todo.done = 0.0;
        } else if !todo.is_done() {
            todo.done = now;
        }
        Ok(())
    }

    /// Ticks what was given to this conversation.
    pub fn finished(&mut self, work: &str, now: f64) {
        if work.is_empty() {
            return;
        }
        for todo in &mut self.todos {
            if !todo.is_done() && todo.link == work {
                todo.done = now;
            }
        }
    }

    /// Removes a task. What it was given to goes on.
    pub fn remove(&mut self, id: &str) -> Result<(), Refused> {
        self.todo(id)?;
        self.todos.retain(|todo| todo.id != id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_takes_the_first_line_as_the_title() {
        let mut backlog = Backlog::default();
        let id = backlog.add("Fix the shop", "", 1.0).unwrap();
        let todo = backlog.todo(&id).unwrap();
        assert_eq!(
            (todo.title.as_str(), todo.note.as_str()),
            ("Fix the shop", "")
        );
        assert_eq!((todo.made, todo.done, todo.link.as_str()), (1.0, 0.0, ""));
        assert_eq!(id, "t1");
    }

    #[test]
    fn add_keeps_the_rest_as_the_note() {
        let mut backlog = Backlog::default();
        let id = backlog
            .add("Title\n\nNote line\nmore", "/p/shop", 2.0)
            .unwrap();
        let todo = backlog.todo(&id).unwrap();
        assert_eq!(
            (todo.title.as_str(), todo.note.as_str()),
            ("Title", "Note line\nmore")
        );
        assert_eq!(todo.project, "/p/shop");
        let id = backlog.add("  \n\n  Real title\nNote", "", 3.0).unwrap();
        let todo = backlog.todo(&id).unwrap();
        assert_eq!(
            (todo.title.as_str(), todo.note.as_str()),
            ("Real title", "Note")
        );
    }

    #[test]
    fn add_cuts_a_long_title_and_keeps_everything_in_the_note() {
        let mut backlog = Backlog::default();
        let long = "a".repeat(200);
        let text = format!("{long}\nsecond line");
        let id = backlog.add(&text, "", 1.0).unwrap();
        let todo = backlog.todo(&id).unwrap();
        assert!(todo.title.chars().count() <= TITLE_WIDTH);
        assert_eq!(todo.note, text.trim());
    }

    #[test]
    fn add_refuses_empty_text() {
        let mut backlog = Backlog::default();
        assert_eq!(
            backlog.add("  \n ", "", 1.0),
            Err(Refused("Write the task first"))
        );
    }

    #[test]
    fn ids_are_never_used_twice_after_a_removal() {
        let mut backlog = Backlog::default();
        let first = backlog.add("One", "", 1.0).unwrap();
        let second = backlog.add("Two", "", 2.0).unwrap();
        backlog.remove(&first).unwrap();
        let third = backlog.add("Three", "", 3.0).unwrap();
        assert_eq!(
            (first.as_str(), second.as_str(), third.as_str()),
            ("t1", "t2", "t3")
        );
        assert_eq!(backlog.remove("t9"), Err(GONE));
        assert_eq!(backlog.todo("t9"), Err(GONE));
    }

    #[test]
    fn a_task_is_given_again_until_it_is_done() {
        let mut backlog = Backlog::default();
        let id = backlog.add("Do it", "", 1.0).unwrap();
        backlog.link(&id, "c1").unwrap();
        backlog.link(&id, "c2").unwrap();
        assert_eq!(backlog.todo(&id).unwrap().link, "c2");
        backlog.tick(&id, true, 2.0).unwrap();
        assert_eq!(backlog.link(&id, "c3"), Err(DONE));
    }

    #[test]
    fn finished_ticks_only_its_own() {
        let mut backlog = Backlog::default();
        let first = backlog.add("One", "", 1.0).unwrap();
        let second = backlog.add("Two", "", 1.0).unwrap();
        backlog.link(&first, "c1").unwrap();
        backlog.link(&second, "c2").unwrap();
        backlog.finished("", 2.0);
        assert!(!backlog.todo(&first).unwrap().is_done());
        backlog.finished("c1", 3.0);
        assert_eq!(backlog.todo(&first).unwrap().done, 3.0);
        assert!(!backlog.todo(&second).unwrap().is_done());
    }

    #[test]
    fn tick_keeps_the_date_when_already_done() {
        let mut backlog = Backlog::default();
        let id = backlog.add("Do it", "", 1.0).unwrap();
        backlog.tick(&id, true, 2.0).unwrap();
        backlog.tick(&id, true, 3.0).unwrap();
        assert_eq!(backlog.todo(&id).unwrap().done, 2.0);
        backlog.tick(&id, false, 4.0).unwrap();
        assert_eq!(backlog.todo(&id).unwrap().done, 0.0);
    }

    #[test]
    fn change_collapses_the_title_and_trims_the_note() {
        let mut backlog = Backlog::default();
        let id = backlog.add("Old", "", 1.0).unwrap();
        backlog
            .change(
                &id,
                Rewrite {
                    title: Some("  Fix   the   bug  ".into()),
                    note: Some("  Do it now  ".into()),
                    project: Some("/p/shop".into()),
                },
            )
            .unwrap();
        let todo = backlog.todo(&id).unwrap();
        assert_eq!(
            (
                todo.title.as_str(),
                todo.note.as_str(),
                todo.project.as_str()
            ),
            ("Fix the bug", "Do it now", "/p/shop")
        );
        assert_eq!(
            backlog.change(
                &id,
                Rewrite {
                    title: Some("   ".into()),
                    ..Rewrite::default()
                }
            ),
            Err(Refused("A task needs a title"))
        );
        assert_eq!(backlog.change("t9", Rewrite::default()), Err(GONE));
        let long = "b".repeat(200);
        backlog
            .change(
                &id,
                Rewrite {
                    title: Some(long),
                    ..Rewrite::default()
                },
            )
            .unwrap();
        assert!(backlog.todo(&id).unwrap().title.chars().count() <= TITLE_WIDTH);
    }

    #[test]
    fn said_reads_the_title_then_the_note() {
        let mut backlog = Backlog::default();
        let id = backlog.add("Title", "", 1.0).unwrap();
        assert_eq!(backlog.todo(&id).unwrap().said(), "Title");
        let id = backlog.add("Title\nNote", "", 1.0).unwrap();
        assert_eq!(backlog.todo(&id).unwrap().said(), "Title\n\nNote");
    }
}

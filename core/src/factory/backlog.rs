//! What the user wants done, written once, and the conversation each task was given to. Where it stands is read from there.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::conversation::Refused;
use crate::factory::listed::Listed;
use crate::text::shorten;

/// The most characters a title keeps.
const TITLE_WIDTH: usize = 160;
/// The most columns the user can add.
const COLUMNS: usize = 12;

/// The most tasks one list can add: a whole file pasted by mistake does not fill the board.
const AT_ONCE: usize = 100;

/// There is no such task any more.
const GONE: Refused = Refused("this task is no longer there");
/// Nobody works on what is done.
const DONE: Refused = Refused("this task is done: untick it first");
/// There is no such column any more.
const NO_COLUMN: Refused = Refused("this column is no longer there");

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

/// A column the user added to the board: what is dropped there goes to one of its takers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Column {
    /// Its id, never used twice.
    pub id: String,
    /// Agents and workflows, by id.
    pub takers: Vec<String>,
}

/// The tasks, and the columns of their board.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Backlog {
    /// The tasks, oldest first.
    pub todos: Vec<Todo>,
    /// The columns the user added, in the order they were added.
    pub columns: Vec<Column>,
    /// Until when what is done was put out of sight, by the key of its project, "" for all of them.
    cleared: BTreeMap<String, f64>,
    /// How many tasks and columns were ever made: an id is never used twice.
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
    /// What the user settled, written at the end of the note.
    pub settled: Vec<Settled>,
}

/// A question about a task, and what the user answers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settled {
    /// The question.
    pub q: String,
    /// The answer, "" when there is none: it is then left out.
    pub answer: String,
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
        let title = title(first);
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

    /// Adds a task for each item of a list, or none of them.
    pub fn add_each(&mut self, text: &str, project: &str, now: f64) -> Result<(), Refused> {
        let texts = Listed::read(text).texts;
        if texts.is_empty() {
            return Err(Refused("There is nothing to do in this list"));
        }
        if texts.len() > AT_ONCE {
            return Err(Refused(
                "This list is too long: add 100 tasks at most at once",
            ));
        }
        for text in texts {
            self.add(&text, project, now)?;
        }
        Ok(())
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
        let answered = |one: &&Settled| !one.answer.trim().is_empty();
        let settled = rewrite.settled.iter().filter(answered);
        let lines: Vec<String> = settled
            .map(|one| format!("- {} {}", one.q.trim(), one.answer.trim()))
            .collect();
        if !lines.is_empty() {
            todo.note = format!("{}\n\n{}", todo.note, lines.join("\n"))
                .trim()
                .to_owned();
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

    /// Whether what was given to this conversation is still to be ticked.
    pub fn is_open(&self, work: &str) -> bool {
        let mut given = self.todos.iter().filter(|todo| todo.link == work);
        !work.is_empty() && given.any(|todo| !todo.is_done())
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

    /// Puts what is done out of sight, in a project or in all of them (""). Nothing is removed.
    pub fn clear(&mut self, project: &str, now: f64) {
        if project.is_empty() {
            self.cleared.clear();
        }
        self.cleared.insert(project.into(), now);
    }

    /// Whether what was done at this time, in this project, was put out of sight.
    pub fn is_cleared(&self, project: &str, at: f64) -> bool {
        let until = ["", project].map(|key| self.cleared.get(key));
        until.into_iter().flatten().any(|until| at <= *until)
    }

    /// Adds a column to the board. Gives its id.
    pub fn add_column(&mut self, takers: Vec<String>) -> Result<String, Refused> {
        let takers = each_once(takers)?;
        if self.columns.len() >= COLUMNS {
            return Err(Refused("There are enough columns"));
        }
        self.made += 1;
        let id = format!("k{}", self.made);
        self.columns.push(Column {
            id: id.clone(),
            takers,
        });
        Ok(id)
    }

    /// Changes who takes what is dropped on a column.
    pub fn set_column(&mut self, id: &str, takers: Vec<String>) -> Result<(), Refused> {
        let column = self.columns.iter_mut().find(|column| column.id == id);
        column.ok_or(NO_COLUMN)?.takers = each_once(takers)?;
        Ok(())
    }

    /// Removes a column. The cards it has show in the others.
    pub fn remove_column(&mut self, id: &str) -> Result<(), Refused> {
        let at = self.columns.iter().position(|column| column.id == id);
        self.columns.remove(at.ok_or(NO_COLUMN)?);
        Ok(())
    }

    /// Takes a task back: it is to do again.
    pub fn take_back(&mut self, id: &str) -> Result<(), Refused> {
        let todo = self.todo_mut(id)?;
        todo.done = 0.0;
        todo.link.clear();
        Ok(())
    }
}

/// The title of a task written with these words: their first line.
pub fn title(text: &str) -> String {
    shorten(text.lines().next().unwrap_or(""), TITLE_WIDTH)
}

/// The takers of a column, each once. A column without any would take nothing.
fn each_once(mut takers: Vec<String>) -> Result<Vec<String>, Refused> {
    let mut seen = BTreeSet::new();
    takers.retain(|id| seen.insert(id.clone()));
    if takers.is_empty() {
        return Err(Refused("Pick who takes what is dropped there"));
    }
    Ok(takers)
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
    fn what_is_done_goes_out_of_sight_until_then_and_there() {
        let mut backlog = Backlog::default();
        backlog.clear("/p/shop", 5.0);
        let gone = |backlog: &Backlog| {
            let of = |(project, at)| backlog.is_cleared(project, at);
            [("/p/shop", 5.0), ("/p/shop", 6.0), ("/p/other", 1.0)].map(of)
        };
        assert_eq!(gone(&backlog), [true, false, false]);
        backlog.clear("", 6.0);
        assert_eq!(gone(&backlog), [true, true, true]);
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
    fn add_each_writes_the_items_or_nothing() {
        let mut backlog = Backlog::default();
        let list = "- One\n  why\n- [x] Old\n- Two";
        backlog.add_each(list, "/p/shop", 1.0).unwrap();
        let of = |todo: &Todo| [&todo.title, &todo.note, &todo.project].map(Clone::clone);
        let all: Vec<_> = backlog.todos.iter().map(of).collect();
        assert_eq!(all, [["One", "why", "/p/shop"], ["Two", "", "/p/shop"]]);
        assert!(backlog.add_each("- [x] Old", "", 1.0).is_err());
        assert!(
            backlog
                .add_each(&"- a\n".repeat(AT_ONCE + 1), "", 1.0)
                .is_err()
        );
        assert_eq!(backlog.todos.len(), 2);
        backlog.add_each(&"- a\n".repeat(AT_ONCE), "", 1.0).unwrap();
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
        assert!(backlog.is_open("c1") && !backlog.is_open("") && !backlog.is_open("c9"));
        backlog.finished("c1", 3.0);
        assert!(!backlog.is_open("c1"));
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
                    ..Rewrite::default()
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
    fn what_the_user_settles_ends_the_note() {
        let mut backlog = Backlog::default();
        let id = backlog.add("Export", "", 1.0).unwrap();
        let settle = |q: &str, answer: &str| Settled {
            q: q.into(),
            answer: answer.into(),
        };
        let rewrite = Rewrite {
            note: Some("As a file.".into()),
            settled: vec![settle("Which format?", " CSV "), settle("Where?", " ")],
            ..Rewrite::default()
        };
        backlog.change(&id, rewrite).unwrap();
        let note = &backlog.todo(&id).unwrap().note;
        assert_eq!(note, "As a file.\n\n- Which format? CSV");
    }

    #[test]
    fn said_reads_the_title_then_the_note() {
        let mut backlog = Backlog::default();
        let id = backlog.add("Title", "", 1.0).unwrap();
        assert_eq!(backlog.todo(&id).unwrap().said(), "Title");
        let id = backlog.add("Title\nNote", "", 1.0).unwrap();
        assert_eq!(backlog.todo(&id).unwrap().said(), "Title\n\nNote");
    }

    #[test]
    fn add_column_gives_an_id_and_keeps_the_order_without_duplicates() {
        let mut backlog = Backlog::default();
        let id = backlog
            .add_column(vec!["a1".into(), "a1".into(), "f1".into()])
            .unwrap();
        assert_eq!(id, "k1");
        assert_eq!(backlog.columns[0].takers, ["a1", "f1"]);
        assert_eq!(backlog.add_column(vec!["a2".into()]).unwrap(), "k2");
        assert_eq!(
            backlog.add_column(vec![]),
            Err(Refused("Pick who takes what is dropped there"))
        );
    }

    #[test]
    fn add_column_refuses_more_than_enough() {
        let mut backlog = Backlog::default();
        for _ in 0..COLUMNS {
            backlog.add_column(vec!["a1".into()]).unwrap();
        }
        assert_eq!(
            backlog.add_column(vec!["a1".into()]),
            Err(Refused("There are enough columns"))
        );
    }

    #[test]
    fn set_and_remove_column() {
        let mut backlog = Backlog::default();
        let id = backlog.add_column(vec!["a1".into()]).unwrap();
        backlog
            .set_column(&id, vec!["a2".into(), "a2".into(), "f1".into()])
            .unwrap();
        assert_eq!(backlog.columns[0].takers, ["a2", "f1"]);
        assert_eq!(
            backlog.set_column(&id, vec![]),
            Err(Refused("Pick who takes what is dropped there"))
        );
        assert_eq!(
            backlog.set_column("k9", vec!["a1".into()]),
            Err(Refused("this column is no longer there"))
        );
        backlog.remove_column(&id).unwrap();
        assert!(backlog.columns.is_empty());
        assert_eq!(
            backlog.remove_column(&id),
            Err(Refused("this column is no longer there"))
        );
    }

    #[test]
    fn take_back_makes_a_task_to_do_again() {
        let mut backlog = Backlog::default();
        let id = backlog.add("Do it", "", 1.0).unwrap();
        backlog.link(&id, "c1").unwrap();
        backlog.tick(&id, true, 2.0).unwrap();
        backlog.take_back(&id).unwrap();
        let todo = backlog.todo(&id).unwrap();
        assert_eq!((todo.done, todo.link.as_str()), (0.0, ""));
        assert_eq!(backlog.take_back("t9"), Err(GONE));
    }
}

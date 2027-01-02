//! How the user arranges their sessions: the order of the projects, the pinned ones, and the groups inside each.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::conversation::Refused;

/// The arrangement. A project is named by its key, a session by its id.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    /// The projects the user placed, in their order.
    order: Vec<String>,
    /// The projects kept at the top.
    pins: BTreeSet<String>,
    /// The groups of each project, in the order they were made.
    groups: BTreeMap<String, Vec<String>>,
    /// The group of each session that is in one.
    filed: BTreeMap<String, String>,
    /// The session above each one that is under another. It is in the group of that one.
    under: BTreeMap<String, String>,
    /// When the user put away each session that is, in Unix seconds.
    archived: BTreeMap<String, f64>,
    /// When the user put away each project that is, in Unix seconds. What was put away in it before stays so after.
    closed: BTreeMap<String, f64>,
}

impl Library {
    /// Where a project goes: the pinned ones first, the ones nobody placed last.
    pub fn rank(&self, project: &str) -> (bool, usize) {
        let place = self.order.iter().position(|key| key == project);
        (!self.pinned(project), place.unwrap_or(usize::MAX))
    }

    /// The project is kept at the top.
    pub fn pinned(&self, project: &str) -> bool {
        self.pins.contains(project)
    }

    /// The groups of a project.
    pub fn groups(&self, project: &str) -> &[String] {
        self.groups.get(project).map_or(&[], Vec::as_slice)
    }

    /// The group of a session, "" for none.
    pub fn group_of(&self, session: &str) -> &str {
        let head = self.under.get(session).map_or(session, String::as_str);
        self.filed.get(head).map_or("", String::as_str)
    }

    /// The session this one is under, "" for none.
    pub fn above(&self, session: &str) -> &str {
        self.under.get(session).map_or("", String::as_str)
    }

    /// Refuses to put a session under this one. There is one level only: more could not be read.
    pub fn fits(&self, session: &str, above: &str) -> Result<(), Refused> {
        if session == above {
            Err(Refused("a session cannot be under itself"))
        } else if !self.above(above).is_empty() {
            Err(Refused("this session is already under another one"))
        } else if self.under.values().any(|head| head == session) {
            Err(Refused("this session has others under it"))
        } else {
            Ok(())
        }
    }

    /// Puts a session under another one of its project.
    pub fn put_under(&mut self, session: &str, above: &str) -> Result<(), Refused> {
        self.fits(session, above)?;
        self.filed.remove(session);
        self.under.insert(session.into(), above.into());
        Ok(())
    }

    /// Puts a session that comes from another one under it, or where that one is when it is `apart`.
    pub fn follow(
        &mut self,
        session: &str,
        other: &str,
        project: &str,
        apart: bool,
    ) -> Result<(), Refused> {
        let above = match self.above(other) {
            "" if apart => {
                let group = self.group_of(other).to_owned();
                return self.file(session, project, &group);
            }
            "" => other.to_owned(),
            above => above.to_owned(),
        };
        self.put_under(session, &above)
    }

    /// When a session was put away, if it was.
    pub fn archived_at(&self, session: &str) -> Option<f64> {
        self.archived.get(session).copied()
    }

    /// Puts a session away at this time, or takes it back without one. Its place is kept.
    pub fn archive(&mut self, session: &str, at: Option<f64>) {
        match at {
            Some(at) => self.archived.insert(session.into(), at),
            None => self.archived.remove(session),
        };
    }

    /// When a project was put away, if it was.
    pub fn closed_at(&self, project: &str) -> Option<f64> {
        self.closed.get(project).copied()
    }

    /// Puts a project away at this time, or takes it back without one. Its place, its pin and its groups are kept.
    pub fn close(&mut self, project: &str, at: Option<f64>) {
        match at {
            Some(at) => self.closed.insert(project.into(), at),
            None => self.closed.remove(project),
        };
    }

    /// Forgets a session that is gone. The ones under it take its place in its group.
    pub fn forget(&mut self, session: &str) {
        let group = self.filed.remove(session);
        self.under.remove(session);
        self.archived.remove(session);
        self.under.retain(|below, above| {
            if above != session {
                return true;
            }
            if let Some(group) = &group {
                self.filed.insert(below.clone(), group.clone());
            }
            false
        });
    }

    /// Forgets a project that holds no session any more: its place, its pin and its groups.
    pub fn forget_project(&mut self, project: &str) {
        self.order.retain(|key| key != project);
        self.pins.remove(project);
        self.groups.remove(project);
        self.closed.remove(project);
    }

    /// Keeps a project at the top, or no longer.
    pub fn pin(&mut self, project: &str, on: bool) {
        if on {
            self.pins.insert(project.into());
        } else {
            self.pins.remove(project);
        }
    }

    /// Puts a project beside another one. It takes its pin, or its lack of one: it would not stay there otherwise.
    ///
    /// `shown` holds every project in the order the user sees.
    pub fn place(&mut self, shown: Vec<String>, project: &str, beside: &str, after: bool) {
        if project == beside {
            return;
        }
        self.order = shown;
        self.order.retain(|key| key != project);
        let neighbour = self.order.iter().position(|key| key == beside);
        let at = neighbour.map_or(self.order.len(), |at| at + usize::from(after));
        self.order.insert(at, project.into());
        self.pin(project, self.pinned(beside));
    }

    /// Adds a group to a project.
    pub fn add_group(&mut self, project: &str, name: &str) -> Result<(), Refused> {
        let name = self.free_name(project, name, None)?;
        self.groups.entry(project.into()).or_default().push(name);
        Ok(())
    }

    /// Renames a group. `sessions` are the ones of its project: those inside follow.
    pub fn rename_group<'a>(
        &mut self,
        project: &str,
        name: &str,
        to: &str,
        sessions: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), Refused> {
        self.known(project, name)?;
        let to = self.free_name(project, to, Some(name))?;
        for session in sessions {
            if let Some(group) = self.filed.get_mut(session).filter(|group| *group == name) {
                group.clone_from(&to);
            }
        }
        let groups = self.groups.entry(project.into()).or_default();
        if let Some(group) = groups.iter_mut().find(|group| *group == name) {
            *group = to;
        }
        Ok(())
    }

    /// Removes a group. `sessions` are the ones of its project: those inside go back right under it.
    pub fn remove_group<'a>(
        &mut self,
        project: &str,
        name: &str,
        sessions: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), Refused> {
        self.known(project, name)?;
        for session in sessions {
            if self.group_of(session) == name {
                self.filed.remove(session);
            }
        }
        if let Some(groups) = self.groups.get_mut(project) {
            groups.retain(|group| group != name);
        }
        Ok(())
    }

    /// Puts a session in a group of its project, "" for none. It is no longer under another one.
    pub fn file(&mut self, session: &str, project: &str, group: &str) -> Result<(), Refused> {
        if group.is_empty() {
            self.filed.remove(session);
        } else {
            self.known(project, group)?;
            self.filed.insert(session.into(), group.into());
        }
        self.under.remove(session);
        Ok(())
    }

    /// Refuses a group the project does not have.
    pub fn known(&self, project: &str, group: &str) -> Result<(), Refused> {
        if self.groups(project).iter().any(|name| name == group) {
            Ok(())
        } else {
            Err(Refused("this project has no such group"))
        }
    }

    /// A name for a group, without its outer blanks. `own` is the name it has now.
    fn free_name(&self, project: &str, name: &str, own: Option<&str>) -> Result<String, Refused> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Refused("a group needs a name"));
        }
        let taken = self
            .groups(project)
            .iter()
            .filter(|group| Some(group.as_str()) != own)
            .any(|group| group.to_lowercase() == name.to_lowercase());
        if taken {
            return Err(Refused("this project already has a group with this name"));
        }
        Ok(name.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The projects as they show.
    fn arranged(library: &Library) -> Vec<&'static str> {
        let mut keys = vec!["a", "b", "c"];
        keys.sort_by_key(|key| library.rank(key));
        keys
    }

    /// Moves a project the way the page does.
    fn place(library: &mut Library, project: &str, beside: &str, after: bool) {
        let shown = arranged(library).into_iter().map(Into::into).collect();
        library.place(shown, project, beside, after);
    }

    #[test]
    fn a_project_goes_where_it_is_put_and_takes_the_pin_of_its_neighbour() {
        let mut library = Library::default();
        place(&mut library, "c", "a", false);
        assert_eq!(arranged(&library), ["c", "a", "b"]);
        library.pin("b", true);
        assert_eq!(arranged(&library), ["b", "c", "a"]);
        place(&mut library, "a", "b", true);
        assert_eq!(arranged(&library), ["b", "a", "c"]);
        assert!(library.pinned("a"));
        place(&mut library, "b", "c", true);
        assert_eq!(arranged(&library), ["a", "c", "b"]);
        assert!(!library.pinned("b"));
        place(&mut library, "a", "a", true);
        assert_eq!(arranged(&library), ["a", "c", "b"]);
    }

    #[test]
    fn a_group_belongs_to_one_project() {
        let mut library = Library::default();
        library.add_group("a", "UI").unwrap();
        library.add_group("b", "UI").unwrap();
        library.file("1", "a", "UI").unwrap();
        library.file("2", "b", "UI").unwrap();
        assert!(library.file("1", "c", "UI").is_err());
        library.rename_group("a", "UI", "Screens", ["1"]).unwrap();
        assert_eq!(
            (library.group_of("1"), library.group_of("2")),
            ("Screens", "UI")
        );
        library.remove_group("b", "UI", ["2"]).unwrap();
        assert_eq!((library.group_of("2"), library.groups("b").len()), ("", 0));
        library.file("1", "a", "").unwrap();
        assert_eq!(library.group_of("1"), "");
    }

    #[test]
    fn a_session_is_under_another_one_and_in_its_group() {
        let mut library = Library::default();
        library.add_group("a", "UI").unwrap();
        library.file("low", "a", "UI").unwrap();
        library.put_under("low", "top").unwrap();
        assert_eq!((library.above("low"), library.group_of("low")), ("top", ""));
        library.file("top", "a", "UI").unwrap();
        assert_eq!(library.group_of("low"), "UI");
        for (session, above) in [("top", "top"), ("other", "low"), ("top", "other")] {
            assert!(
                library.put_under(session, above).is_err(),
                "{session} under {above}"
            );
        }
        assert!(library.file("low", "a", "Nope").is_err());
        assert_eq!(library.above("low"), "top", "a refusal changes nothing");
        library.file("low", "a", "").unwrap();
        assert_eq!((library.above("low"), library.group_of("low")), ("", ""));
    }

    #[test]
    fn a_session_goes_under_the_one_it_comes_from_or_beside_it() {
        let mut library = Library::default();
        library.add_group("a", "UI").unwrap();
        library.file("top", "a", "UI").unwrap();
        library.follow("low", "top", "a", false).unwrap();
        library.follow("next", "low", "a", false).unwrap();
        library.follow("twin", "low", "a", true).unwrap();
        library.follow("apart", "top", "a", true).unwrap();
        let above = ["low", "next", "twin", "apart"].map(|id| library.above(id));
        assert_eq!(above, ["top", "top", "top", ""]);
        assert_eq!(library.group_of("apart"), "UI");
        library.forget("top");
        assert_eq!((library.above("low"), library.group_of("low")), ("", "UI"));
    }

    #[test]
    fn a_name_is_not_empty_and_not_taken_in_its_project() {
        let mut library = Library::default();
        library.add_group("a", " UI ").unwrap();
        assert!(library.add_group("a", "ui").is_err() && library.add_group("a", " ").is_err());
        library.add_group("a", "API").unwrap();
        assert!(library.rename_group("a", "API", "Ui", []).is_err());
        library.rename_group("a", "UI", "ui", []).unwrap();
        assert_eq!(library.groups("a"), ["ui", "API"]);
        assert!(library.rename_group("a", "nope", "x", []).is_err());
    }
}

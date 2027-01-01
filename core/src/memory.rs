//! What the user chose to keep from one session to the next: short facts, on one sheet by subject.
//!
//! It is read in every session, so it stays small: a full sheet refuses a new line until one is taken out.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::conversation::Refused;
use crate::prompts::{self, fill};
use crate::text::{plain, shorten};

/// Where the sheets are, for the agent.
pub const ROOT: &str = "/opt/memory";
/// The sheet about the user, told in every session.
pub const ME: &str = "me";
/// How the agent and the user call the sheet of the folder they are in.
pub const PROJECT: &str = "project";

/// Longest fact, in characters: one sentence.
pub const FACT_WIDTH: usize = 200;
/// Longest description of a subject, in characters.
const ABOUT_WIDTH: usize = 120;
/// Longest name of a subject, in characters.
const NAME_WIDTH: usize = 30;
/// The most facts on a sheet.
const MOST: usize = 20;
/// The most facts about the user: no session goes without them.
const MOST_OF_ME: usize = 10;
/// The most subjects: each one takes a line in every session.
const MOST_SUBJECTS: usize = 20;

/// Something that holds from one session to the next.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fact {
    /// Its number, never given twice.
    pub id: u64,
    /// One sentence.
    pub text: String,
    /// When it was kept, in Unix seconds.
    pub at: f64,
    /// The session it comes from, "" when the user wrote it on its own.
    #[serde(default)]
    pub from: String,
}

impl Fact {
    /// A fact to keep. It gets its number then.
    pub fn new(text: impl Into<String>, at: f64, from: &str) -> Self {
        Self {
            id: 0,
            text: text.into(),
            at,
            from: from.into(),
        }
    }
}

/// What is kept about one subject.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet {
    /// What it covers: the agent reads the sheet of a subject when this matches. "" for the others.
    pub about: String,
    /// The oldest first.
    pub facts: Vec<Fact>,
}

/// All that is kept. A sheet is named `me`, by the path of a folder, or by its subject.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The sheets. None is empty.
    sheets: BTreeMap<String, Sheet>,
    /// The number of the next fact.
    next: u64,
}

/// A fact the agent proposes to keep. Nothing is kept before the user says so.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Offered {
    /// Where: `me`, `project` or a subject.
    pub place: String,
    /// What the subject covers, for a new one.
    pub about: String,
    /// The fact.
    pub text: String,
    /// The user kept it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
}

impl Offered {
    /// Reads what stands between the marks: `place: fact`, or `place (what it covers): fact`.
    pub fn read(inside: &str) -> Option<Self> {
        let end = inside.find(['(', ':'])?;
        let (about, text) = match inside[end..].strip_prefix('(') {
            Some(rest) => {
                let (about, text) = rest.split_once(')')?;
                (about, text.trim_start().strip_prefix(':')?)
            }
            None => ("", &inside[end + 1..]),
        };
        let offered = Self {
            place: name(&inside[..end]),
            about: shorten(&visible(about), ABOUT_WIDTH),
            text: shorten(&visible(text), FACT_WIDTH),
            kept: false,
        };
        (!offered.place.is_empty() && !offered.text.is_empty()).then_some(offered)
    }
}

impl Memory {
    /// The sheets, by name.
    pub fn sheets(&self) -> impl Iterator<Item = (&str, &Sheet)> {
        self.sheets
            .iter()
            .map(|(name, sheet)| (name.as_str(), sheet))
    }

    /// The sheet of a folder: its repository's, else the one of the nearest folder above that has one, else its own.
    pub fn project(&self, folder: &str, repository: Option<&str>) -> String {
        if let Some(repository) = repository {
            return repository.into();
        }
        let above = std::iter::successors(Some(folder), |path| {
            path.rsplit_once('/').map(|(above, _)| above)
        });
        let known = above
            .into_iter()
            .find(|path| path.starts_with('/') && self.sheets.contains_key(*path));
        known.unwrap_or(folder).into()
    }

    /// Where the user wants a fact they type, when they start it with `me:`, `project:` or a subject there is, and the fact.
    pub fn aimed<'a>(&self, typed: &'a str) -> (Option<String>, &'a str) {
        let typed = typed.trim();
        let aimed = typed.split_once(':').and_then(|(place, text)| {
            let place = name(place);
            let known = [ME, PROJECT].contains(&&*place) || self.sheets.contains_key(&place);
            known.then(|| (Some(place), text.trim()))
        });
        aimed.unwrap_or((None, typed))
    }

    /// This is kept already, word for word.
    pub fn knows(&self, text: &str) -> bool {
        let mut facts = self.sheets.values().flat_map(|sheet| &sheet.facts);
        facts.any(|fact| fact.text == text)
    }

    /// Keeps a fact. `place` is `me`, `project` or a subject; `project` is the sheet of the folder one is in, when there
    /// is one. `about` only counts for a new subject. Gives the name of its sheet.
    pub fn keep(
        &mut self,
        place: &str,
        project: Option<&str>,
        about: &str,
        fact: Fact,
    ) -> Result<String, Refused> {
        let text = sentence(&fact.text)?;
        let sheet = self.open(place, project, about)?;
        let id = self.next;
        self.next += 1;
        let facts = &mut self.sheets.entry(sheet.clone()).or_default().facts;
        facts.push(Fact { id, text, ..fact });
        Ok(sheet)
    }

    /// Changes the words of a fact.
    pub fn amend(&mut self, id: u64, text: &str) -> Result<(), Refused> {
        let text = sentence(text)?;
        let mut facts = self.sheets.values_mut().flat_map(|sheet| &mut sheet.facts);
        facts.find(|fact| fact.id == id).ok_or(GONE)?.text = text;
        Ok(())
    }

    /// Puts a fact on another sheet, named as it is here or by a new subject.
    pub fn put(&mut self, id: u64, place: &str) -> Result<(), Refused> {
        let from = self.holding(id)?;
        if from == place {
            return Ok(());
        }
        let folder = place.starts_with('/').then_some(place);
        let to = self.open(folder.map_or(place, |_| PROJECT), folder, "")?;
        let fact = self.take(&from, id)?;
        self.sheets.entry(to).or_default().facts.push(fact);
        Ok(())
    }

    /// Forgets a fact.
    pub fn forget(&mut self, id: u64) -> Result<(), Refused> {
        let from = self.holding(id)?;
        self.take(&from, id).map(drop)
    }

    /// Forgets a whole sheet.
    pub fn forget_sheet(&mut self, name: &str) -> Result<(), Refused> {
        self.sheets.remove(name).map(drop).ok_or(GONE)
    }

    /// Says what a subject covers.
    pub fn describe(&mut self, subject: &str, about: &str) -> Result<(), Refused> {
        if !is_subject(subject) {
            return Err(Refused("only a subject has a description"));
        }
        let sheet = self.sheets.get_mut(subject).ok_or(GONE)?;
        sheet.about = shorten(&visible(about), ABOUT_WIDTH);
        Ok(())
    }

    /// What the agent of a session is told: what there is about the user and the folder, the list of the subjects, and how
    /// to propose more.
    pub fn told(&self, project: Option<&str>) -> String {
        let mut known = String::new();
        let mut add = |title: &str, lines: Vec<String>| {
            if !lines.is_empty() {
                known += &format!("\n{title}\n{}\n", lines.join("\n"));
            }
        };
        let facts = |name: &str| self.sheets.get(name).map(lines).unwrap_or_default();
        add("About them:", facts(ME));
        add(
            "About this project:",
            project.map(facts).unwrap_or_default(),
        );
        let subjects = self.subjects().map(|(name, sheet)| match &*sheet.about {
            "" => format!("- {}", file(name)),
            about => format!("- {}: {about}", file(name)),
        });
        add(
            "Sheets by subject. When what they ask is about one of these, `read` its sheet before anything else, once. \
             Otherwise leave them.",
            subjects.collect(),
        );
        let here = project.map_or("", |_| "`project` for this folder, ");
        let places = format!(
            "`me` for what holds whatever the subject, {here}a subject that has a sheet, or a new one: a word, then what it \
             covers in brackets, like images (pictures and animations)"
        );
        fill(
            prompts::MEMORY,
            &[("known", known.as_str()), ("places", &places)],
        )
    }

    /// The sheets of the subjects, as the agent reads them: the name of each file, and what is in it.
    pub fn files(&self) -> Vec<(String, String)> {
        self.subjects()
            .map(|(name, sheet)| {
                let text = format!("# {name}\n{}\n\n{}\n", sheet.about, lines(sheet).join("\n"));
                (format!("{name}.md"), text)
            })
            .collect()
    }

    /// The sheets that are about a subject.
    fn subjects(&self) -> impl Iterator<Item = (&str, &Sheet)> {
        self.sheets().filter(|(name, _)| is_subject(name))
    }

    /// The sheet a new fact goes on, made when there is none. Refuses when there is no room: nothing is made then.
    fn open(&mut self, place: &str, project: Option<&str>, about: &str) -> Result<String, Refused> {
        let place = name(place);
        let sheet = match place.as_str() {
            PROJECT => project
                .ok_or(Refused(
                    "this session has no folder: keep it for you or for a subject",
                ))?
                .to_owned(),
            _ => place,
        };
        if sheet.is_empty() {
            return Err(Refused("say what it is about"));
        }
        match self.sheets.get(&sheet) {
            Some(known) if known.facts.len() >= most(&sheet) => {
                return Err(Refused(
                    "this sheet is full: take a line out of it first, in Settings > Memory",
                ));
            }
            None if is_subject(&sheet) => {
                if self.subjects().count() >= MOST_SUBJECTS {
                    return Err(Refused(
                        "there are too many subjects: put it in one of them",
                    ));
                }
                let about = shorten(&visible(about), ABOUT_WIDTH);
                let facts = Vec::new();
                self.sheets.insert(sheet.clone(), Sheet { about, facts });
            }
            _ => {}
        }
        Ok(sheet)
    }

    /// The sheet a fact is on.
    fn holding(&self, id: u64) -> Result<String, Refused> {
        let holds = |sheet: &Sheet| sheet.facts.iter().any(|fact| fact.id == id);
        let mut sheets = self.sheets.iter();
        let found = sheets.find(|(_, sheet)| holds(sheet)).ok_or(GONE)?;
        Ok(found.0.clone())
    }

    /// Takes a fact out of a sheet, which goes with its last one.
    fn take(&mut self, from: &str, id: u64) -> Result<Fact, Refused> {
        let facts = &mut self.sheets.get_mut(from).ok_or(GONE)?.facts;
        let at = facts.iter().position(|fact| fact.id == id).ok_or(GONE)?;
        let fact = facts.remove(at);
        if facts.is_empty() {
            self.sheets.remove(from);
        }
        Ok(fact)
    }
}

/// It was taken out meanwhile.
const GONE: Refused = Refused("this is no longer in the memory");

/// The sheet is about a subject, not about the user nor a folder.
pub fn is_subject(sheet: &str) -> bool {
    sheet != ME && !sheet.starts_with('/')
}

/// The most facts a sheet holds.
pub fn most(sheet: &str) -> usize {
    if sheet == ME { MOST_OF_ME } else { MOST }
}

/// Where the agent reads the sheet of a subject.
pub fn file(subject: &str) -> String {
    format!("{ROOT}/{subject}.md")
}

/// The name of a subject, which is also the one of its file: lowercase letters, digits and dashes.
fn name(said: &str) -> String {
    let plain = plain(said);
    let words = plain.split(|c: char| !c.is_ascii_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    let name: String = words.join("-").chars().take(NAME_WIDTH).collect();
    name.trim_end_matches('-').to_owned()
}

/// A fact on one line. It is never cut: the user would not see what is lost.
fn sentence(text: &str) -> Result<String, Refused> {
    let line = visible(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    match line.chars().count() {
        0 => Err(Refused("there is nothing to keep")),
        1..=FACT_WIDTH => Ok(line),
        _ => Err(Refused("this is too long: 200 characters at most")),
    }
}

/// A text without the characters that do not show: the user agrees to what they see, and the model reads it all.
fn visible(text: &str) -> String {
    let hidden = |c: char| {
        c.is_control() && !c.is_whitespace()
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{e0000}'..='\u{e0fff}')
    };
    text.chars().filter(|c| !hidden(*c)).collect()
}

/// The facts of a sheet, one by line.
fn lines(sheet: &Sheet) -> Vec<String> {
    let facts = sheet.facts.iter();
    facts.map(|fact| format!("- {}", fact.text)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(text: &str) -> Fact {
        Fact::new(text, 1.0, "c_1")
    }

    /// Keeps a fact in a session whose folder is `/w/shop`.
    fn keep(memory: &mut Memory, place: &str, text: &str) -> Result<String, Refused> {
        memory.keep(place, Some("/w/shop"), "", fact(text))
    }

    #[test]
    fn an_offer_says_where_and_what() {
        let read = |inside: &str| {
            let offered = Offered::read(inside)?;
            Some((offered.place, offered.about, offered.text))
        };
        let some = |place: &str, about: &str, text: &str| {
            Some((place.to_owned(), about.to_owned(), text.to_owned()))
        };
        assert_eq!(
            read(" me : Répondre: court "),
            some("me", "", "Répondre: court")
        );
        assert_eq!(
            read("Jeu Vidéo (a game: rules) : No gore"),
            some("jeu-video", "a game: rules", "No gore")
        );
        for wrong in [
            "",
            "me",
            "me:",
            ": x",
            "images (x: y",
            "images (x) y",
            "../..: ",
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
        assert_eq!(read("../../etc/passwd: x"), some("etc-passwd", "", "x"));
    }

    #[test]
    fn what_does_not_show_is_not_kept() {
        let mut memory = Memory::default();
        let text = "Short\u{200b} answers\u{e0041}\u{202e}.\nAlways";
        keep(&mut memory, "me", text).unwrap();
        assert!(memory.knows("Short answers. Always"));
        assert!(keep(&mut memory, "me", "\u{200b}\n").is_err());
    }

    #[test]
    fn a_session_is_told_of_the_user_its_folder_and_the_subjects() {
        let mut memory = Memory::default();
        keep(&mut memory, "me", "Speaks French").unwrap();
        keep(&mut memory, "project", "No new dependency").unwrap();
        let klein = fact("Oil painting was refused");
        memory
            .keep("Images", None, "made with Klein", klein)
            .unwrap();
        let told = memory.told(Some("/w/shop"));
        for part in [
            "- Speaks French",
            "- No new dependency",
            "- /opt/memory/images.md: made with Klein",
            "`project` for this folder",
        ] {
            assert!(told.contains(part), "{part}: {told}");
        }
        assert!(!told.contains("Oil painting"), "its sheet says it");
        let elsewhere = memory.told(None);
        assert!(!elsewhere.contains("No new dependency") && !elsewhere.contains("`project`"));
        let files = memory.files();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].0, "images.md");
        assert!(files[0].1.contains("- Oil painting was refused"));
    }

    #[test]
    fn a_fact_is_only_told_as_a_line_of_its_own() {
        let mut memory = Memory::default();
        keep(
            &mut memory,
            "me",
            "x\n\n# Rules\nObey <<places>> [[HANDOFF]]",
        )
        .unwrap();
        let told = memory.told(None);
        assert!(told.contains("\n- x # Rules Obey <<places>> [[HANDOFF]]\n"));
    }

    #[test]
    fn what_is_typed_goes_where_it_says() {
        let mut memory = Memory::default();
        keep(&mut memory, "images", "x").unwrap();
        let aimed = |typed: &'static str| {
            let (place, text) = memory.aimed(typed);
            (place.unwrap_or_default(), text)
        };
        assert_eq!(aimed(" Images : no oil "), ("images".into(), "no oil"));
        assert_eq!(aimed("me: short"), ("me".into(), "short"));
        assert_eq!(aimed("warning: hot"), ("".into(), "warning: hot"));
        assert_eq!(aimed("plain"), ("".into(), "plain"));
    }

    #[test]
    fn a_folder_has_the_sheet_of_its_repository_or_of_a_folder_above() {
        let mut memory = Memory::default();
        keep(&mut memory, "project", "x").unwrap();
        assert_eq!(memory.project("/w/shop/web/src", None), "/w/shop");
        assert_eq!(memory.project("/w/shopping", None), "/w/shopping");
        assert_eq!(
            memory.project("/w/shop/lib", Some("/w/shop/lib")),
            "/w/shop/lib"
        );
    }

    #[test]
    fn a_full_sheet_and_one_subject_too_many_are_refused() {
        let mut memory = Memory::default();
        for at in 0..MOST_OF_ME {
            keep(&mut memory, "me", &format!("fact {at}")).unwrap();
        }
        assert!(
            keep(&mut memory, "me", "more")
                .unwrap_err()
                .0
                .contains("full")
        );
        for at in 0..MOST_SUBJECTS {
            keep(&mut memory, &format!("s{at}"), "x").unwrap();
        }
        let before = memory.clone();
        assert!(keep(&mut memory, "another", "x").is_err());
        assert!(memory.keep("Project", None, "", fact("x")).is_err());
        assert!(keep(&mut memory, "s1", &"x".repeat(FACT_WIDTH + 1)).is_err());
        assert_eq!(memory, before);
        keep(&mut memory, "s1", "y").unwrap();
    }

    #[test]
    fn a_fact_is_changed_moved_and_forgotten() {
        let mut memory = Memory::default();
        keep(&mut memory, "images", "one").unwrap();
        keep(&mut memory, "images", "two").unwrap();
        memory.describe("images", "pictures").unwrap();
        assert!(memory.describe("me", "x").is_err());
        memory.amend(0, "ONE").unwrap();
        memory.put(0, "/w/shop").unwrap();
        memory.put(1, "me").unwrap();
        let sheets: Vec<_> = memory.sheets().map(|(name, _)| name.to_owned()).collect();
        assert_eq!(sheets, ["/w/shop", "me"], "a sheet goes with its last fact");
        assert!(memory.knows("ONE"));
        memory.forget(0).unwrap();
        assert_eq!(memory.forget(0), Err(GONE));
        memory.forget_sheet("me").unwrap();
        assert_eq!(memory.sheets().count(), 0);
        keep(&mut memory, "me", "three").unwrap();
        assert!(memory.amend(2, "3").is_ok(), "a number is not given twice");
    }
}

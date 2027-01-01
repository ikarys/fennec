//! What can be called while a message that starts with `/` is being typed.

use serde::Serialize;

use crate::command::{self, Command, Scope};
use crate::skill::Skill;
use crate::view::pick::Pick;

/// Chooses who answers.
const MODEL: &str = "model";
/// Starts another session.
const NEW: &str = "new";
/// Sums the conversation up.
const COMPACT: &str = "compact";
/// Keeps a fact for the next sessions.
pub const REMEMBER: &str = "remember";
/// What Fennec does itself, with what each does.
const OWN: [(&str, &str); 4] = [
    (MODEL, "Choose who answers"),
    (NEW, "Start another session"),
    (COMPACT, "Sum up the conversation, to free the context"),
    (REMEMBER, "Keep a fact for your next sessions"),
];
/// Where these come from.
const FENNEC: &str = "Fennec";
/// Shorter words are only looked for in the names: they are in every description.
const TELLING: usize = 3;

/// The list over the line, and the command that is being written.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Menu {
    /// What can be picked, the best first.
    pub picks: Vec<Choice>,
    /// The command whose name is written in full.
    pub command: Option<Expected>,
}

/// A line of the list. Its name comes in three parts, to show the one that was typed.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Choice {
    /// The name before what was typed.
    pub before: String,
    /// What was typed.
    pub word: String,
    /// The name after it.
    pub after: String,
    /// What it does.
    pub what: String,
    /// Where it comes from.
    pub from: &'static str,
    /// What picking it does.
    pub act: Act,
}

/// What picking a line does.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Act {
    /// Puts this in the line, to go on writing.
    Write {
        /// The line.
        text: String,
    },
    /// Has this model answer.
    Model {
        /// Its name.
        model: String,
    },
    /// Starts another session.
    New,
    /// Sums the conversation up.
    Compact,
}

/// What a command expects after its name.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Expected {
    /// How to write it.
    pub usage: String,
    /// What it does.
    pub what: String,
    /// Where its file is.
    pub path: String,
    /// What the file says.
    pub text: String,
}

/// Where a message is being typed.
#[derive(Debug, Clone, Copy, Default)]
pub struct Around<'a> {
    /// The commands of the user, the ones that win first.
    pub commands: &'a [Command],
    /// The skills the agent has: calling one tells it to use it.
    pub skills: &'a [Skill],
    /// Who can answer. Empty where it is not chosen.
    pub models: &'a [Pick],
    /// Another session can be started from here.
    pub session: bool,
}

/// Fennec does this itself.
pub fn is_own(name: &str) -> bool {
    OWN.iter().any(|(own, _)| *own == name)
}

impl Menu {
    /// What there is for this line. Nothing for a path or for words.
    pub fn of(typed: &str, around: Around<'_>) -> Self {
        let Some(rest) = typed.strip_prefix('/') else {
            return Self::default();
        };
        let named = command::called(typed);
        let find = |name| around.commands.iter().find(|one| one.name == name);
        let command = named.and_then(find).map(Expected::of);
        let skill = || {
            around
                .skills
                .iter()
                .find(|one| Some(one.name.as_str()) == named)
        };
        let command = command.or_else(|| {
            let ours = around.session && named == Some(REMEMBER);
            ours.then(Expected::of_remember)
        });
        let command = command.or_else(|| skill().map(Expected::of_skill));
        let picks = match rest.split_once(char::is_whitespace) {
            None => names(&rest.to_lowercase(), around),
            Some((MODEL, asked)) if command.is_none() => models(asked, around.models),
            Some(_) => Vec::new(),
        };
        Self { picks, command }
    }
}

impl Expected {
    /// What this command expects.
    fn of(command: &Command) -> Self {
        let Command { name, hint, .. } = command;
        Self {
            usage: format!("/{name} {hint}").trim_end().to_owned(),
            what: command.what.clone(),
            path: command.path.clone(),
            text: command.text.clone(),
        }
    }
}

impl Expected {
    /// How to keep a fact.
    fn of_remember() -> Self {
        Self {
            usage: format!("/{REMEMBER} the fact, or me: the fact, or a subject: the fact"),
            what: "Kept for this project when it does not say where. The model is not asked."
                .into(),
            path: String::new(),
            text: String::new(),
        }
    }

    /// What calling this skill does.
    fn of_skill(skill: &Skill) -> Self {
        Self {
            usage: format!("/{} what to use it for", skill.name),
            what: skill.what.clone(),
            path: skill.path.clone(),
            text: String::new(),
        }
    }
}

/// The commands that match, the ones named like it first.
fn names(wanted: &str, around: Around<'_>) -> Vec<Choice> {
    let kept = around.commands.iter().map(|command| {
        let from = match command.scope {
            Scope::Project => "this project",
            Scope::User => "yours",
        };
        (command.name.as_str(), command.what.as_str(), from)
    });
    let own = OWN.into_iter().filter(|(name, _)| {
        let useful = match *name {
            MODEL => !around.models.is_empty(),
            _ => around.session,
        };
        useful && !around.commands.iter().any(|command| command.name == *name)
    });
    let own = own.map(|(name, what)| (name, what, FENNEC));
    let taken = |name: &str| is_own(name) || around.commands.iter().any(|one| one.name == name);
    let skills = around.skills.iter().filter(|skill| !taken(&skill.name));
    let skills = skills.map(|skill| {
        let from = match skill.scope {
            Scope::Project => "skill of this project",
            Scope::User => "your skill",
        };
        (skill.name.as_str(), skill.what.as_str(), from)
    });
    let mut found: Vec<(u8, Choice)> = kept
        .chain(own)
        .chain(skills)
        .filter_map(|(name, what, from)| {
            let rank = rank(wanted, name, what)?;
            Some((rank, choice(wanted, name, what, from)))
        })
        .collect();
    // Stable: the same ranks stay in their order.
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, choice)| choice).collect()
}

/// How well a command matches, 0 for the best. `None` when it does not.
fn rank(wanted: &str, name: &str, what: &str) -> Option<u8> {
    let name = name.to_lowercase();
    if name == wanted {
        Some(0)
    } else if name.starts_with(wanted) {
        Some(1)
    } else if name.contains(wanted) {
        Some(2)
    } else {
        let telling = wanted.chars().count() >= TELLING;
        (telling && what.to_lowercase().contains(wanted)).then_some(3)
    }
}

/// The line of a command.
fn choice(wanted: &str, name: &str, what: &str, from: &'static str) -> Choice {
    // Names are ASCII: a place in the lowercase name is a place in the name.
    let start = name.to_ascii_lowercase().find(wanted);
    let (start, end) = start.map_or((0, 0), |start| (start, start + wanted.len()));
    Choice {
        before: format!("/{}", &name[..start]),
        word: name[start..end].to_owned(),
        after: name[end..].to_owned(),
        what: what.to_owned(),
        from,
        act: match name {
            NEW if from == FENNEC => Act::New,
            COMPACT if from == FENNEC => Act::Compact,
            _ => Act::Write {
                text: format!("/{name} "),
            },
        },
    }
}

/// The models that hold these words.
fn models(asked: &str, models: &[Pick]) -> Vec<Choice> {
    let asked = asked.trim().to_lowercase();
    let matching = models
        .iter()
        .filter(|pick| !pick.off_limits && pick.label.to_lowercase().contains(&asked));
    matching
        .map(|pick| Choice {
            before: pick.label.clone(),
            word: String::new(),
            after: String::new(),
            what: String::new(),
            from: if pick.on { "answers now" } else { "" },
            act: Act::Model {
                model: pick.value.clone(),
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command, with what it does.
    fn made(name: &str, what: &str, scope: Scope) -> Command {
        let file = format!("---\ndescription: {what}\nargument-hint: <what>\n---\nDo it.");
        Command::read(name, &file, scope, format!("{name}.md")).unwrap()
    }

    /// The names offered for a line, in a session with a few commands and two models.
    fn offered(typed: &str) -> Vec<String> {
        let menu = menu(typed);
        let name = |one: &Choice| format!("{}[{}]{}", one.before, one.word, one.after);
        menu.picks.iter().map(name).collect()
    }

    /// The menu of a line there.
    fn menu(typed: &str) -> Menu {
        let commands = [
            made("prefix", "Rename things", Scope::Project),
            made("fix", "Fix a bug", Scope::User),
            made("spike", "Explore one question", Scope::User),
        ];
        let models = [
            Pick::new("a", "Glimmer", true),
            Pick::new("b", "Qwen", false),
        ];
        let around = Around {
            commands: &commands,
            models: &models,
            session: true,
            ..Around::default()
        };
        Menu::of(typed, around)
    }

    #[test]
    fn a_slash_lists_everything_in_order() {
        let all = [
            "/[]prefix",
            "/[]fix",
            "/[]spike",
            "/[]model",
            "/[]new",
            "/[]compact",
            "/[]remember",
        ];
        assert_eq!(offered("/"), all);
        let from: Vec<&str> = menu("/").picks.iter().map(|one| one.from).collect();
        assert_eq!(from[..3], ["this project", "yours", "yours"]);
        assert_eq!(from[3..], [FENNEC; 4]);
    }

    #[test]
    fn the_name_itself_comes_before_the_ones_that_hold_it() {
        assert_eq!(offered("/fix"), ["/[fix]", "/pre[fix]"]);
        assert_eq!(offered("/FI"), ["/[fi]x", "/pre[fi]x"]);
    }

    #[test]
    fn a_description_is_looked_in_for_a_telling_word_only() {
        assert_eq!(offered("/question"), ["/[]spike"]);
        assert_eq!(offered("/ex"), [""; 0]);
    }

    #[test]
    fn words_and_paths_offer_nothing() {
        for typed in ["", "fix", " /fix", "/etc/hosts is wrong", "/unknown it"] {
            assert_eq!(menu(typed), Menu::default(), "{typed}");
        }
    }

    #[test]
    fn a_command_written_in_full_says_what_it_expects() {
        assert_eq!(menu("/fi").command, None);
        for typed in ["/fix", "/fix ", "/fix the total\nand more"] {
            let command = menu(typed).command.unwrap();
            assert_eq!(
                (command.usage.as_str(), command.text.as_str()),
                ("/fix <what>", "Do it.")
            );
        }
        assert_eq!(menu("/fix the total").picks, []);
    }

    #[test]
    fn a_model_is_picked_by_a_part_of_its_name() {
        assert_eq!(offered("/model "), ["Glimmer[]", "Qwen[]"]);
        let picks = menu("/model qw").picks;
        let model = "b".into();
        assert_eq!((picks.len(), &picks[0].act), (1, &Act::Model { model }));
    }

    #[test]
    fn picking_writes_the_name_or_starts_a_session() {
        let text = "/fix ".into();
        assert_eq!(menu("/fix").picks[0].act, Act::Write { text });
        assert_eq!(menu("/new").picks[0].act, Act::New);
        assert_eq!(menu("/comp").picks[0].act, Act::Compact);
    }

    #[test]
    fn what_makes_no_sense_here_is_not_offered() {
        assert_eq!(Menu::of("/", Around::default()), Menu::default());
    }

    #[test]
    fn a_command_of_the_user_wins_over_the_one_of_fennec() {
        let commands = [
            made(NEW, "Mine", Scope::User),
            made(MODEL, "Mine too", Scope::User),
            made(COMPACT, "And mine", Scope::User),
            made(REMEMBER, "Mine again", Scope::User),
        ];
        let models = [Pick::new("a", "Glimmer", true)];
        let around = Around {
            commands: &commands,
            models: &models,
            session: true,
            ..Around::default()
        };
        let menu = Menu::of("/", around);
        assert_eq!(menu.picks.len(), 4);
        let text = "/new ".into();
        assert_eq!(menu.picks[0].act, Act::Write { text });
        assert_eq!(Menu::of("/model g", around).picks, []);
    }

    #[test]
    fn a_skill_is_called_like_a_command_which_wins_over_it() {
        let skill = |name: &str| {
            let file = "---\ndescription: Write a decision record\n---\nSteps.";
            Skill::read(name, file, Scope::User, format!("~/{name}")).unwrap()
        };
        let (commands, skills) = (
            [made("fix", "Fix a bug", Scope::User)],
            [skill("adr"), skill("fix")],
        );
        let around = Around {
            commands: &commands,
            skills: &skills,
            ..Around::default()
        };
        let menu = Menu::of("/", around);
        let from: Vec<_> = menu
            .picks
            .iter()
            .map(|pick| (pick.after.as_str(), pick.from))
            .collect();
        assert_eq!(from, [("fix", "yours"), ("adr", "your skill")]);
        let named = Menu::of("/adr the database", around).command.unwrap();
        assert_eq!(
            (named.what.as_str(), named.text.as_str()),
            ("Write a decision record", "")
        );
        assert_eq!(
            Menu::of("/fix it", around).command.unwrap().what,
            "Fix a bug"
        );
    }
}

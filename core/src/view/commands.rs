//! What can be called while a message that starts with `/` or `#` is being typed.
//!
//! The sign alone shows what is used most, in a few lines. The skills can be many: they have their own list.

use std::borrow::Cow;

use serde::Serialize;

use crate::command::{self, Command, Scope};
use crate::conversation::{Conversation, Role};
use crate::machine::is_by_hand;
use crate::ran;
use crate::shortcut::Shortcut;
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
/// Shows the skills.
const SKILLS: &str = "skills";
/// What Fennec does itself, with what each does.
const OWN: [(&str, &str); 5] = [
    (MODEL, "Choose who answers"),
    (NEW, "Start another session"),
    (COMPACT, "Sum up the conversation, to free the context"),
    (REMEMBER, "Keep a fact for your next sessions"),
    (SKILLS, "Find a skill"),
];
/// Where these come from.
const FENNEC: &str = "Fennec";
/// Shorter words are only looked for in the names: they are in every description.
const TELLING: usize = 3;
/// How many of the last ones called come first.
const RECENT: usize = 5;
/// How many are shown once a name is being typed: one more letter does better than a longer list.
const FOUND: usize = 8;

/// The list over the line, and the command that is being written.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Menu {
    /// What can be picked, the best first.
    pub picks: Vec<Choice>,
    /// The command whose name is written in full.
    pub command: Option<Expected>,
    /// The first word of the line, sign included, when it is more than words for the agent. "" otherwise.
    pub called: String,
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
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
    /// The names called before, the last one first.
    pub recent: &'a [String],
    /// Who can answer. Empty where it is not chosen.
    pub models: &'a [Pick],
    /// Another session can be started from here.
    pub session: bool,
}

/// What can be called, before it is known to match.
#[derive(Debug, Clone)]
struct Callable<'a> {
    /// Its name.
    name: &'a str,
    /// What it does.
    what: Cow<'a, str>,
    /// Where it comes from.
    from: &'static str,
}

/// What the user called in a session, and when. What the factory tells its agents does not count.
pub fn called_in(c: &Conversation) -> Vec<(f64, String)> {
    let said = c.messages.iter().filter(|_| !c.is_work());
    said.filter(|said| said.role == Role::User && !said.prompt.is_empty())
        .filter_map(|said| Some((said.at, command::called(&said.text)?.to_owned())))
        .collect()
}

/// The names called, each one once, the last one first.
pub fn last_called(mut called: Vec<(f64, String)>) -> Vec<String> {
    called.sort_by(|(one, _), (other, _)| other.total_cmp(one));
    let mut names: Vec<String> = Vec::new();
    for (_, name) in called {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// Fennec does this itself.
pub fn is_own(name: &str) -> bool {
    OWN.iter().any(|(own, _)| *own == name)
}

impl Menu {
    /// What there is for this line. Nothing for a path or for words.
    pub fn of(typed: &str, around: Around<'_>) -> Self {
        let menu = Self::listed(typed, around);
        let ours = |name| own(around).iter().any(|one| one.name == name);
        let known = menu.command.is_some() || command::called(typed).is_some_and(ours);
        let first = typed.split(char::is_whitespace).next();
        let called = first.filter(|_| known).unwrap_or_default().into();
        Self { called, ..menu }
    }

    /// The same, before its first word is looked at.
    fn listed(typed: &str, around: Around<'_>) -> Self {
        if let Some(rest) = typed.strip_prefix('#').filter(|_| around.session) {
            return Self::elsewhere(typed, rest);
        }
        if let Some(command) = ran::command(typed) {
            return Self {
                command: Some(Expected::of_run(command)),
                ..Self::default()
            };
        }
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
            None if rest.is_empty() => first(around),
            None => named_like(&rest.to_lowercase(), around),
            Some((SKILLS, asked)) if command.is_none() => skills_like(asked, around),
            Some((MODEL, asked)) if command.is_none() => models(asked, around.models),
            Some(_) => Vec::new(),
        };
        Self {
            picks,
            command,
            ..Self::default()
        }
    }

    /// Where a message that starts with `#` can go, `rest` being what follows the sign.
    fn elsewhere(typed: &str, rest: &str) -> Self {
        let wanted = rest.to_lowercase();
        let named = Shortcut::ALL.into_iter();
        let named = named.filter(|one| one.name().starts_with(&wanted));
        Self {
            picks: named
                .map(|one| Choice {
                    before: "#".into(),
                    word: wanted.clone(),
                    after: one.name()[wanted.len()..].into(),
                    what: one.what().into(),
                    from: "",
                    act: Act::Write {
                        text: format!("#{} ", one.name()),
                    },
                })
                .collect(),
            command: Shortcut::of(typed).map(|(goes, _)| Expected {
                usage: format!("#{} {}", goes.name(), goes.expects()),
                what: goes.what().into(),
                path: String::new(),
                text: String::new(),
            }),
            ..Self::default()
        }
    }
}

impl Expected {
    /// What happens to a command of the machine that is sent.
    fn of_run(command: &str) -> Self {
        let what = if is_by_hand(command) {
            "Opens in the terminal, for your password. The model does not see it"
        } else {
            "Runs at once on your machine. The model reads what it prints: no secrets"
        };
        Self {
            usage: "! command".into(),
            what: what.into(),
            path: String::new(),
            text: String::new(),
        }
    }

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

/// What the sign alone shows: the last ones called, what Fennec does, then the commands of the user.
fn first(around: Around<'_>) -> Vec<Choice> {
    let (kept, skills) = (kept(around), skills(around));
    let called = |name: &String| kept.iter().chain(&skills).find(|one| one.name == *name);
    let last: Vec<Callable<'_>> = around
        .recent
        .iter()
        .filter_map(called)
        .take(RECENT)
        .cloned()
        .collect();
    let others = kept
        .iter()
        .filter(|one| last.iter().all(|other| other.name != one.name));
    // These two have their sign: `#session` and `#remember`. Typed, they still work.
    let own: Vec<_> = own(around)
        .into_iter()
        .filter(|one| ![NEW, REMEMBER].contains(&one.name))
        .collect();
    last.iter()
        .chain(&own)
        .chain(others)
        .map(|one| choice("", one))
        .collect()
}

/// What matches the name that is being typed, the ones named like it first. Skills are looked for by their name only: some
/// word of it is in every description.
fn named_like(wanted: &str, around: Around<'_>) -> Vec<Choice> {
    let told = kept(around).into_iter().chain(own(around));
    let told = told.map(|one| (rank(wanted, one.name, &one.what), one));
    let skills = skills(around).into_iter();
    let skills = skills.map(|one| (rank(wanted, one.name, ""), one));
    let mut found = sorted(wanted, told.chain(skills));
    found.truncate(FOUND);
    found
}

/// The skills that hold these words, all of them for none.
fn skills_like(asked: &str, around: Around<'_>) -> Vec<Choice> {
    let wanted = asked.trim().to_lowercase();
    let skills = skills(around).into_iter();
    sorted(
        &wanted,
        skills.map(|one| (rank(&wanted, one.name, &one.what), one)),
    )
}

/// The ones that match, the best first.
fn sorted<'a>(
    wanted: &str,
    ranked: impl Iterator<Item = (Option<u8>, Callable<'a>)>,
) -> Vec<Choice> {
    let mut found: Vec<_> = ranked
        .filter_map(|(rank, one)| Some((rank?, one)))
        .collect();
    // Stable: the same ranks stay in their order.
    found.sort_by_key(|(rank, _)| *rank);
    found.iter().map(|(_, one)| choice(wanted, one)).collect()
}

/// The commands of the user.
fn kept(around: Around<'_>) -> Vec<Callable<'_>> {
    let kept = around.commands.iter().map(|command| Callable {
        name: &command.name,
        what: Cow::from(&command.what),
        from: match command.scope {
            Scope::Project => "this project",
            Scope::User => "yours",
        },
    });
    kept.collect()
}

/// What Fennec does that makes sense there, and that no command of the user took the name of.
fn own(around: Around<'_>) -> Vec<Callable<'static>> {
    let own = OWN.into_iter().filter(|(name, _)| {
        let useful = match *name {
            MODEL => !around.models.is_empty(),
            SKILLS => !around.skills.is_empty(),
            _ => around.session,
        };
        useful && !around.commands.iter().any(|command| command.name == *name)
    });
    let own = own.map(|(name, what)| Callable {
        name,
        what: match (name, around.skills.len()) {
            (SKILLS, many @ 2..) => format!("Find one of your {many} skills").into(),
            _ => what.into(),
        },
        from: FENNEC,
    });
    own.collect()
}

/// The skills whose name calls nothing else.
fn skills(around: Around<'_>) -> Vec<Callable<'_>> {
    let taken = |name: &str| is_own(name) || around.commands.iter().any(|one| one.name == name);
    let skills = around.skills.iter().filter(|skill| !taken(&skill.name));
    let skills = skills.map(|skill| Callable {
        name: &skill.name,
        what: Cow::from(&skill.what),
        from: match skill.scope {
            Scope::Project => "skill of this project",
            Scope::User => "your skill",
        },
    });
    skills.collect()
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
fn choice(wanted: &str, Callable { name, what, from }: &Callable<'_>) -> Choice {
    // Names are ASCII: a place in the lowercase name is a place in the name.
    let start = name.to_ascii_lowercase().find(wanted);
    let (start, end) = start.map_or((0, 0), |start| (start, start + wanted.len()));
    Choice {
        before: format!("/{}", &name[..start]),
        word: name[start..end].to_owned(),
        after: name[end..].to_owned(),
        what: what.clone().into_owned(),
        from,
        act: match *name {
            NEW if *from == FENNEC => Act::New,
            COMPACT if *from == FENNEC => Act::Compact,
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
    use crate::conversation::Message;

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
        let all = ["/[]model", "/[]compact", "/[]prefix", "/[]fix", "/[]spike"];
        assert_eq!(offered("/"), all);
        let from: Vec<&str> = menu("/").picks.iter().map(|one| one.from).collect();
        assert_eq!(from[..2], [FENNEC; 2]);
        assert_eq!(from[2..], ["this project", "yours", "yours"]);
    }

    #[test]
    fn a_command_of_the_machine_says_what_sending_it_does() {
        let said = |typed| menu(typed).command.map(|one| one.what);
        assert!(said("!ls").unwrap().contains("no secrets"));
        assert!(said("!").unwrap().contains("no secrets"));
        assert!(said("! sudo ls").unwrap().contains("password"));
        assert_eq!(said("![a](b.png)"), None);
        assert!(menu("!ls").picks.is_empty());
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
    fn the_first_word_is_told_once_it_is_more_than_words() {
        for (typed, called) in [
            ("/fix the total", "/fix"),
            ("/compact", "/compact"),
            ("/model gli", "/model"),
            ("#session hello", "#session"),
            ("#task\nhello", "#task"),
            ("!ls -l", "!ls"),
            ("! ls", "!"),
            ("/fi", ""),
            ("/fixes it", ""),
            ("/etc/hosts is wrong", ""),
            ("#sess", ""),
            ("#536 is done", ""),
            ("# Title", ""),
            ("![a](b.png)", ""),
            ("hello", ""),
        ] {
            assert_eq!(menu(typed).called, called, "{typed}");
        }
        let nowhere = Menu::of("/compact", Around::default());
        assert_eq!(nowhere.called, "", "there is no session to sum up");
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
        let commands = [made("fix", "Fix a bug", Scope::User)];
        let skills = skilled(&["adr", "fix"]);
        let around = Around {
            commands: &commands,
            skills: &skills,
            ..Around::default()
        };
        let from = |typed: &str| Menu::of(typed, around).picks[0].from;
        assert_eq!((from("/fix"), from("/adr")), ("yours", "your skill"));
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

    /// Skills of the user, all told the same way.
    fn skilled(names: &[&str]) -> Vec<Skill> {
        let file = "---\ndescription: Write a decision record\n---\nSteps.";
        let read = |name: &&str| Skill::read(name, file, Scope::User, format!("~/{name}"));
        names.iter().filter_map(read).collect()
    }

    /// The names of these lines.
    fn named(menu: &Menu) -> Vec<String> {
        let name = |one: &Choice| format!("{}{}{}", one.before, one.word, one.after);
        menu.picks.iter().map(name).collect()
    }

    #[test]
    fn a_hash_lists_where_a_message_can_go() {
        assert_eq!(
            offered("#"),
            ["#[]session", "#[]sub", "#[]task", "#[]remember"]
        );
        assert_eq!(offered("#S"), ["#[s]ession", "#[s]ub"]);
        // A sign that is longer than its small letter.
        assert_eq!(offered("#tas\u{212a}"), ["#[task]"]);
        let text = "#sub ".into();
        assert_eq!(menu("#su").picks[0].act, Act::Write { text });
        let written = menu("#task water the plants");
        assert_eq!(
            (written.picks.len(), written.command.unwrap().usage),
            (0, "#task what to do later".into())
        );
        for typed in ["# Title", "#536", "##", "#é", "a #", "#tasks"] {
            assert_eq!(menu(typed), Menu::default(), "{typed}");
        }
        // A new request starts a session already.
        assert_eq!(Menu::of("#", Around::default()), Menu::default());
    }

    #[test]
    fn the_skills_have_their_own_list() {
        let skills = skilled(&["adr", "audit", "record-sound"]);
        let commands = [made("fix", "Fix a bug", Scope::User)];
        let around = Around {
            commands: &commands,
            skills: &skills,
            ..Around::default()
        };
        let bare = Menu::of("/", around);
        assert_eq!(named(&bare), ["/skills", "/fix"]);
        assert_eq!(bare.picks[0].what, "Find one of your 3 skills");
        let text = "/skills ".into();
        assert_eq!(bare.picks[0].act, Act::Write { text });
        let listed = named(&Menu::of("/skills ", around));
        assert_eq!(listed, ["/adr", "/audit", "/record-sound"]);
        // The name first, then what it does.
        let found = named(&Menu::of("/skills Record", around));
        assert_eq!(found, ["/record-sound", "/adr", "/audit"]);
        assert_eq!(named(&Menu::of("/skills nothing", around)), [""; 0]);
        // Out of their list, a skill is found by its name alone.
        assert_eq!(named(&Menu::of("/record", around)), ["/record-sound"]);
        assert_eq!(named(&Menu::of("/a", around)), ["/adr", "/audit"]);
    }

    #[test]
    fn what_was_called_last_comes_first() {
        let skills = skilled(&["adr", "audit"]);
        let names = ["a", "b", "c", "d", "e"];
        let commands = names.map(|name| made(name, "Do it", Scope::User));
        let recent = ["adr", "gone", "e", "d", "c", "b", "a"].map(String::from);
        let around = Around {
            commands: &commands,
            skills: &skills,
            recent: &recent,
            ..Around::default()
        };
        let bare = named(&Menu::of("/", around));
        assert_eq!(bare, ["/adr", "/e", "/d", "/c", "/b", "/skills", "/a"]);
    }

    #[test]
    fn a_name_being_typed_shows_a_few_lines() {
        let names: Vec<String> = (0..20).map(|n| format!("unity-{n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let skills = skilled(&names);
        let around = Around {
            skills: &skills,
            ..Around::default()
        };
        assert_eq!(Menu::of("/unity", around).picks.len(), FOUND);
        assert_eq!(Menu::of("/skills unity", around).picks.len(), 20);
    }

    #[test]
    fn each_name_called_is_kept_once_from_the_last() {
        let mut c = Conversation::new("c_1".into(), None, 0.0);
        let fix = made("fix", "Fix a bug", Scope::User);
        for (at, typed) in [(1.0, "/fix a"), (2.0, "/fix b")] {
            c.messages.push(Message::heard(fix.fill(typed), at));
        }
        c.say(Role::User, "/etc/hosts", 3.0);
        let mut called = called_in(&c);
        assert_eq!(called.len(), 2);
        called.push((1.5, "ask".into()));
        assert_eq!(last_called(called), ["fix", "ask"]);
    }
}

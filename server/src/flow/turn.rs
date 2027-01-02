//! One turn of the engine for a conversation: waits for the model, tells what it does, counts what it spends.

use std::path::Path;
use std::time::Duration;

use fennec_core::conversation::{Conversation, Phase};
use fennec_core::factory::agent::{Agent, Rights};
use fennec_core::live::Live;
use fennec_core::machine as errand;
use fennec_core::mcp::Lent;
use fennec_core::past;
use fennec_core::step::{Step, Took};
use fennec_engine::protocol::Report;
use serde_json::json;

use crate::engine::Ask;
use crate::error::Result;
use crate::fennec::Fennec;
use crate::ledger;
use crate::live;
use crate::machine;
use crate::mcp::failed;
use crate::memory::{self, Remembered};
use crate::models::take::take;
use crate::store::now;
use crate::workspace::copies::Copies;
use crate::workspace::skills::{self, Found};
use crate::workspace::tree;

/// Longest turn.
const LONGEST: Duration = Duration::from_secs(1800);

/// What the agent reads when it wants to act on the world before its plan is approved.
const PLAN_WAITS: &str =
    "Not now: the user has not approved the plan yet. Nothing was done. Go on without it.";
/// What it reads when it asks for a command on the machine of a user who left it to its work.
const NOBODY_THERE: &str = "Not now: you work alone and nobody is there to allow it. Nothing was done. Do without it, or \
                            say in your result what is left for the user to run.";

/// What an agent that only reads is told when it wants to act on the world.
const NOT_YOURS: &str = "Not yours to do: you only read here. Nothing was done. Say in your answer what you would do, and \
                         the user decides.";

/// Where a turn happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum On {
    /// In the conversation, on the agent's copy.
    Work,
    /// In the conversation, by an agent the user picked, with its rights.
    As(Rights),
    /// In the conversation, on a copy dropped afterwards: nothing can be built. With the rights of who answers.
    Copy(Rights),
    /// Outside the conversation, on a copy dropped afterwards: a reader who did not do the work.
    Apart,
}

impl On {
    /// Where a turn of the conversation happens: with the rights of who the user picked, `None` for its own agent.
    pub fn by(host: Option<&Agent>) -> Self {
        host.map_or(Self::Work, |host| Self::As(host.may))
    }
}

/// What a turn gave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Did {
    /// What was done, line by line.
    pub steps: Vec<Step>,
    /// What it took.
    pub took: Took,
}

impl Did {
    /// Goes on with what another turn did.
    pub fn add(&mut self, next: Self) {
        self.steps.extend(next.steps);
        self.took.ms += next.took.ms;
        self.took.tokens += next.took.tokens;
        self.took.writing += next.took.writing;
    }
}

/// What a turn answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    /// The answer, or why there is none.
    pub text: std::result::Result<String, String>,
    /// What it did, to be kept with what came of it.
    pub did: Did,
    /// There is no answer because the model stopped answering.
    pub model_left: bool,
}

impl Turn {
    /// The one that could not even start.
    fn refused(why: String) -> Self {
        Self {
            text: Err(why),
            did: Did::default(),
            model_left: false,
        }
    }
}

/// Asks the engine, once the model of the conversation answers. What it does is shown meanwhile, unless it is asked apart.
/// It stays on the page until `app.lives.end`: who asks puts what came of it in its place. The words of a `silent` turn
/// are not for the user.
pub fn ask(app: &Fennec, id: &str, prompt: &str, on: On, silent: bool) -> Result<Turn> {
    run(app, id, Some(prompt), on, silent)
}

/// Has the conversation summed up by its own model, and nothing else. It is given what an answer would be: the model
/// server then has almost nothing to read again.
pub fn sum_up(app: &Fennec, id: &str) -> Result<Turn> {
    run(app, id, None, On::Work, false)
}

/// Runs the engine once.
fn run(app: &Fennec, id: &str, prompt: Option<&str>, on: On, silent: bool) -> Result<Turn> {
    let asked = now();
    let taken = match take(app, id)? {
        Ok(taken) => taken,
        Err(why) => return Ok(Turn::refused(why)),
    };
    let (copies, stop) = (app.store.copies(id), app.store.stop(id)?);
    let (work, engine) = (copies.work(), copies.engine());
    let c = app.store.get(id)?;
    // An agent of the factory has the rights the user gave it. A reader asked apart is nobody of the team.
    let job = c.job.as_ref().filter(|_| on != On::Apart);
    // Its own agent is back once a team lent to a session is done.
    let job = job.filter(|job| !job.session || job.seated().is_some());
    // Nobody seated has no right at all.
    let may = job.map(|job| job.seated().map_or(Rights::default(), |agent| agent.may));
    let session = c.session.as_deref().filter(|_| on != On::Apart);
    // Without a session it starts afresh on purpose: an agent of the factory that just sat down, for one.
    let past = session.and_then(|_| past::told(&c.messages));
    let guide = copies.guide();
    let source = c.source.as_deref().map(Path::new);
    let large = source.map(tree::large).unwrap_or_default();
    let skills = skills_told(app, &c, &copies);
    // The tools are at the start of what the model reads: in a session they stay the same at each turn, else its server
    // reads everything again. What cannot be used now is refused when it is asked for.
    // A reader is asked about the work, nothing else.
    let trusted = may.is_none_or(|may| may.write && may.run);
    let loans = if on == On::Apart {
        Vec::new()
    } else {
        app.mcp.lend(trusted)
    };
    let mut lent: Vec<Lent> = loans.iter().map(|loan| loan.lent.clone()).collect();
    let talks = on != On::Apart && job.is_none();
    // Who the user picked keeps the same tools, for the same reason, a shell excepted.
    let hosted = match on {
        On::As(may) | On::Copy(may) => Some(may),
        On::Work | On::Apart => None,
    };
    let bound = hosted.is_some_and(|may| !(may.write && may.run));
    let may = may.or(hosted);
    if talks {
        lent.push(errand::lent());
    }
    // What acts on the world does so for good, whatever happens to the copy: not while a plan waits.
    let not_now = |tool: &str| {
        let acts = loans.iter().any(|loan| loan.acts && loan.lent.name == tool);
        let errand = talks && tool == errand::TOOL;
        if matches!(on, On::Copy(_)) && (acts || errand) {
            Some(PLAN_WAITS)
        } else if bound && acts {
            Some(NOT_YOURS)
        } else if errand && c.phase.under_way() {
            Some(NOBODY_THERE)
        } else {
            None
        }
    };
    // A reader judges what it is shown, and an agent of the factory has its own instructions.
    let recalled = talks.then(|| memory::recall(app, &c)).transpose()?;
    let model = app.models.relay.lend(taken.model)?;
    let painter = app.models.drawing();
    let painter = painter.map(|one| app.models.relay.lend(one)).transpose()?;
    let ask = Ask {
        prompt,
        model: &model,
        effort: &taken.effort,
        context: app.models.context(&model),
        painter: painter.as_deref(),
        work: &work,
        memory: &engine,
        session,
        session_length: c.session_length.filter(|_| on != On::Apart),
        past: past.as_deref(),
        large: &large,
        guide: guide.as_ref().map(|guide| guide.text.as_str()),
        skills: &skills,
        remembers: recalled.as_ref().map(Remembered::given),
        lent: &lent,
        throwaway: matches!(on, On::Copy(_) | On::Apart) || may.is_some_and(|may| !may.write),
        keeps_pictures: hosted.is_some(),
        shell: may.is_none_or(|may| may.run),
        timeout: time_left(&c).unwrap_or(LONGEST).min(LONGEST),
    };
    let shown = on != On::Apart;
    let writes = prompt.is_some() && !ask.throwaway;
    if shown {
        // Nothing depends on what stays of steps that are gone.
        let _ = copies.details().tidy(&c.shown_steps());
        app.lives.begin(id, Live::new(c.next_step, silent, asked));
    }
    let mut on_step = |step: &str| {
        // Missing one line about what it does is no reason to stop it.
        let _ = app.store.update(id, |c| {
            c.activity = step.into();
            count(app, &engine, c);
        });
    };
    let reply = {
        let _use = app.idle.hold();
        live::follow(app, id, &mut on_step, |hear| {
            let mut hear = |report| match report {
                Report::Call { tool, args } => Some(json!(if let Some(why) = not_now(&tool) {
                    failed(why.into())
                } else if talks && tool == errand::TOOL {
                    let mut printed = |text| drop(hear(Report::Printed { text }));
                    machine::call(app, id, &args, bound, &stop, &mut printed)
                } else {
                    app.mcp.call(&loans, &tool, args, &stop)
                })),
                report => hear(report),
            };
            app.engine.ask(&ask, &mut hear, &stop)
        })
    };
    let answered = reply.text.is_ok() && !stop.is_set();
    let live = if shown {
        close(app, id, answered)
    } else {
        Live::default()
    };
    app.store.update(id, |c| {
        if writes {
            c.at_hand.insert(taken.author.clone());
        }
        if shown {
            c.next_step = live.next_step;
            if reply.session.is_some() && c.session != reply.session {
                (c.session, c.session_length) = (reply.session, None);
            }
        }
        count(app, &engine, c);
        ledger::count(app, c, &taken.author, asked);
    })?;
    Ok(Turn {
        model_left: reply.text.is_err() && !model.reachable(),
        text: reply.text,
        did: Did {
            steps: live.steps,
            took: live.took,
        },
    })
}

/// The skills the agent is told of. The user's version of the project, as for its instructions: what the agent writes there
/// counts once accepted.
fn skills_told(app: &Fennec, c: &Conversation, copies: &Copies) -> Vec<Found> {
    let mut skills = skills::known(&app.config.home, Some(&copies.base()));
    let project = c.source.as_deref().unwrap_or_default();
    skills::tell(&mut skills, project, &app.told.read());
    skills
}

/// Ends a turn that was shown, and gives what it did. The page goes on showing it until what came of it is there: this is
/// done on a copy.
fn close(app: &Fennec, id: &str, answered: bool) -> Live {
    let mut live = app.lives.get(id).unwrap_or_default();
    if let Some((step, detail)) = live.close(answered, now()) {
        // A step that cannot be opened is no reason to lose the answer.
        let _ = app.store.copies(id).details().keep(step, &detail);
    }
    live
}

/// What is left of the time an agent was given for its step. `None` for a session, or once its work is over.
pub fn time_left(c: &Conversation) -> Option<Duration> {
    let job = c.job.as_ref().filter(|_| c.phase == Phase::Working)?;
    let given = f64::from(job.seated()?.limit) * 60.0;
    Some(Duration::try_from_secs_f64(given - (now() - job.since)).unwrap_or_default())
}

/// Counts the tokens. The context shown is the conversation's own, not the one of a question asked apart.
fn count(app: &Fennec, memory: &Path, c: &mut Conversation) {
    if let Some(usage) = app.engine.usage(memory, c.session.as_deref()) {
        c.usage = Some(usage);
    }
}

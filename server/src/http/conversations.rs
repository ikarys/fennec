//! The conversations: read one, and everything the user can do in it.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use fennec_core::changes::Passage;
use fennec_core::conversation::Phase;
use fennec_core::factory::lent::Redo;
use fennec_core::filing::Filing;
use fennec_core::host;
use fennec_core::machine::Leave;
use fennec_core::mind::MindChange;
use fennec_core::ran;
use fennec_core::reading::Since;
use fennec_core::remark::{self, Remark};
use fennec_core::shortcut::Shortcut;
use fennec_core::step::Detail;
use fennec_core::view::care::Care;
use fennec_core::view::context::Gauge;
use fennec_core::view::crew::Crew;
use fennec_core::view::entry::key_of;
use fennec_core::view::hosts::{Host, Hosts};
use fennec_core::view::item::Item;
use fennec_core::view::mind::MindView;
use fennec_core::view::pick::Pick;
use fennec_core::view::servers::ServersView;
use fennec_core::view::steps::Doings;
use fennec_core::view::tree::is_archived;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::flow::prepare::{self, Beside};
use crate::flow::{self, catch_up, chat, framing, mission, rewind, run, shortcut};
use crate::http::blocking;
use crate::http::body::Body;
use crate::http::context;
use crate::http::machine::At;
use crate::library::{self, Head};
use crate::machine::{self, explorer, servers};
use crate::memory;
use crate::preview::app::AppView;
use crate::preview::pages::{self, Kind, Pages};
use crate::review::accept::{self, Accepted, Decision};
use crate::review::filed;
use crate::review::filing;
use crate::review::proposal;
use crate::review::reading::{self, Opened};
use crate::store::now;
use crate::workspace::guide::Guide;
use crate::workspace::handed;

/// The program, as handlers get it.
type App = State<Arc<Fennec>>;

/// What the user says of a work whose changes they drop.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Dropped {
    /// Nothing more is to do: its task is done.
    done: bool,
}

/// A conversation, with its place in the tree and what it made.
#[derive(Serialize)]
struct Shown<'a> {
    /// The conversation.
    #[serde(flatten)]
    item: Item<'a>,
    /// The team that will do its plan, when it follows a workflow.
    crew: Option<Crew<'a>>,
    /// It is the work of a task that is still to be ticked.
    has_task: bool,
    /// The group it is in, "" for none.
    group: &'a str,
    /// The groups of its project.
    groups: &'a [String],
    /// The session it is under, "" for none.
    above: &'a str,
    /// The sessions it can be under.
    heads: Vec<Head>,
    /// The instructions of its project its agent follows, when there are some.
    guide: Option<Guide>,
    /// The models and the efforts there are. An agent of the factory has them on its own page.
    brain: Option<MindView>,
    /// Who answers. `None` while it works: that is not chosen then.
    host: Option<Host>,
    /// Who can put its files in its folder. Empty when there is nothing to choose.
    filing: Vec<Pick>,
    /// Those that wait would go at once, were it no longer to ask.
    can_always: bool,
    /// Who gives the word for its commands. Empty while it is the user, each time.
    leave: Vec<Pick>,
    /// How full its model is, `None` before its first answer.
    context: Option<Gauge>,
    /// What it made.
    #[serde(flatten)]
    pages: Pages,
    /// Its app, when it made one.
    app: Option<AppView>,
    /// The servers of its project. `None` without a folder.
    servers: Option<ServersView>,
    /// The last session it prepared that waits to be started.
    beside: Option<Beside>,
    /// What its agent does now.
    live: Option<Doings>,
    /// What can be done to keep it in order. A work of the factory is kept there.
    care: Option<Care>,
}

/// What to do with the app of a conversation.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    /// End it.
    Stop,
    /// Start it, again when it runs.
    Restart,
}

/// An order for an app.
#[derive(Debug, Deserialize)]
pub struct Ordered {
    /// What to do.
    #[serde(rename = "do")]
    order: Order,
}

/// Where a new conversation works.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct New {
    /// The user's folder, "" for none.
    source: String,
    /// A group of this folder's project, "" for none.
    group: String,
    /// The first message, "" when it is not known yet. It is said after: here, only one that cannot be said is refused.
    text: String,
    /// Who puts its files in its folder, as for the other sessions of this folder when absent.
    filing: Option<Filing>,
    /// Who answers, "" for its own agent.
    agent: String,
}

/// Who a session talks to.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Picked {
    /// The one the user chose, "" for its own agent.
    chosen: String,
}

/// A session that is not started yet.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Coming {
    /// Its folder, "" for none.
    folder: String,
    /// What the user chose, when they did.
    chosen: Option<Filing>,
}

/// The changes of a file.
#[derive(Debug, Deserialize)]
pub struct Wanted {
    /// The file.
    path: String,
    /// From when on, what is new to the user when absent.
    since: Option<Since>,
    /// What it was when it went in the folder with these, and not what waits.
    filed: Option<String>,
}

/// Files that went in the folder.
#[derive(Debug, Deserialize)]
pub struct Went {
    /// What names them.
    filed: String,
}

/// Something the user says.
#[derive(Debug, Deserialize)]
pub struct Said {
    /// The message.
    #[serde(default)]
    text: String,
    /// Where the files that go with it are kept.
    #[serde(default)]
    files: Vec<String>,
    /// The user typed it in the line. Any other text, such as a ready answer, can be of the model: it never runs.
    #[serde(default)]
    typed: bool,
}

/// What the user leaves with.
#[derive(Debug, Deserialize)]
pub struct Leaving {
    /// The last word, and its files.
    #[serde(flatten)]
    last: Said,
    /// The workflow whose team does the work, "" for the agent of the session alone.
    #[serde(default)]
    flow: String,
    /// The plan could not be written: the same is asked again, and the rest is not read.
    #[serde(default)]
    again: bool,
}

/// What the user says of the result of a team.
#[derive(Debug, Deserialize)]
pub struct Verdict {
    /// The parts to do again, each with what to change. Empty when all is good.
    #[serde(default)]
    redo: Vec<Redo>,
    /// All is good.
    #[serde(default)]
    good: bool,
}

/// A message that waits.
#[derive(Debug, Deserialize)]
pub struct Unread {
    /// When it was said: it names it.
    at: f64,
}

/// What cannot wait.
#[derive(Debug, Deserialize)]
pub struct Hurried {
    /// When the message was said. Without it, all the notes left to a work.
    at: Option<f64>,
}

/// A message to go back to.
#[derive(Debug, Deserialize)]
pub struct Back {
    /// When it was said: it names it.
    at: f64,
    /// What to say in its place, the same when absent.
    #[serde(default)]
    text: Option<String>,
    /// Where the files that go with this text are kept.
    #[serde(default)]
    files: Vec<String>,
}

/// Answers to the questions of a plan, in their order.
#[derive(Debug, Deserialize)]
pub struct Answers {
    /// One per question.
    answers: Vec<String>,
}

/// What a prepared session starts from, as the user wants it.
#[derive(Debug, Deserialize)]
pub struct Revised {
    /// What to do.
    request: String,
    /// What goes with it.
    knows: Vec<String>,
}

/// What the user chose for a conversation. What is absent stays as it is.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// A proved work is accepted and committed without asking.
    auto_commit: Option<bool>,
    /// Who puts its files in its folder.
    filing: Option<Filing>,
    /// Who gives the word for its commands.
    leave: Option<Leave>,
    /// The group it goes in, "" for none.
    group: Option<String>,
    /// The session it goes under.
    under: Option<String>,
    /// Its name, from now on.
    title: Option<String>,
    /// It is put away, or taken back.
    archived: Option<bool>,
    /// Who answers from the next message on, "" for its own agent.
    agent: Option<String>,
    /// Another model, another effort, from the next message on.
    #[serde(flatten)]
    mind: MindChange,
}

/// Starts a conversation, on a copy of a folder or on nothing.
pub async fn create(State(app): App, Body(new): Body<New>) -> Result<(StatusCode, Json<Value>)> {
    let made = blocking(app, move |app| {
        // Before it is made: a refusal leaves nothing behind.
        let host = host::find(&new.agent, &app.factory.read())?;
        let c = library::start(app, &new.source, &new.group, &new.text)?;
        if let Some(filing) = new.filing.filter(|_| c.source.is_some()) {
            filing::choose(app, &c.id, filing)?;
        }
        if host.is_some() {
            app.store.change(&c.id, |c| Ok(c.talk_to(host)?))?;
        }
        shown(app, &c.id)
    });
    Ok((StatusCode::CREATED, Json(made.await?)))
}

/// Who can put the files of a new session in its folder.
pub async fn filing(State(app): App, Query(coming): Query<Coming>) -> Result<Json<Vec<Pick>>> {
    let picks = blocking(app, move |app| {
        filing::before(app, &coming.folder, coming.chosen)
    });
    picks.await.map(Json)
}

/// Who a session can talk to.
pub async fn hosts(State(app): App, Query(picked): Query<Picked>) -> Result<Json<Hosts>> {
    let hosts = blocking(app, move |app| {
        Ok(Hosts::of(
            &picked.chosen,
            &app.factory.read(),
            &app.models.known(),
        ))
    });
    hosts.await.map(Json)
}

/// One conversation.
pub async fn show(State(app): App, Path(id): Path<String>) -> Result<Json<Value>> {
    act(app, id, |_, _| Ok(())).await
}

/// What changed in one file, which counts as read from then on.
pub async fn diff(
    State(app): App,
    Path(id): Path<String>,
    Query(wanted): Query<Wanted>,
) -> Result<Json<Opened>> {
    blocking(app, move |app| match &wanted.filed {
        Some(filed) => filed::difference(app, &id, filed, &wanted.path).map(Opened::whole),
        None => reading::open(app, &id, &wanted.path, wanted.since),
    })
    .await
    .map(Json)
}

/// A Markdown file, with what changed in it.
pub async fn text(
    State(app): App,
    Path(id): Path<String>,
    Query(at): Query<At>,
) -> Result<Json<Vec<Passage>>> {
    let read = blocking(app, move |app| {
        app.store.get(&id)?;
        pages::text(&app.store.copies(&id), &at.path)
    });
    read.await.map(Json)
}

/// Shows a file in the file explorer of the machine.
pub async fn reveal(
    State(app): App,
    Path(id): Path<String>,
    Body(at): Body<At>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| explorer::show(app, id, &at.path)).await
}

/// What there is to see of a step.
pub async fn step(State(app): App, Path((id, step)): Path<(String, u64)>) -> Result<Json<Detail>> {
    let read = blocking(app, move |app| {
        app.store.get(&id)?;
        let detail = app.store.copies(&id).details().read(step);
        detail.ok_or_else(|| ApiError::missing("What this step showed is gone"))
    });
    read.await.map(Json)
}

/// Says something, or runs a command the user typed. What goes to another session answers with that one.
pub async fn say(
    State(app): App,
    Path(id): Path<String>,
    Body(said): Body<Said>,
) -> Result<Json<Value>> {
    let done = blocking(app, move |app| {
        if let Some(command) = ran::command(&said.text).filter(|_| said.typed) {
            if !said.files.is_empty() {
                return Err(ApiError::invalid(
                    "A command takes no files: remove them first",
                ));
            }
            run::begin(app, &id, command)?;
            return shown(app, &id);
        }
        let Some((goes, what)) = Shortcut::of(&said.text) else {
            chat::hear(app, &id, &named(app, &id, &said.text, &said.files)?)?;
            return shown(app, &id);
        };
        if !said.files.is_empty() {
            let message = format!("#{} takes words only: remove the files first", goes.name());
            return Err(ApiError::invalid(message));
        }
        shown(app, &shortcut::send(app, &id, goes, what)?)
    });
    done.await.map(Json)
}

/// Says what the user thinks of some lines, in one message.
pub async fn remark(
    State(app): App,
    Path(id): Path<String>,
    Body(remarks): Body<Vec<Remark>>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        chat::hear(app, id, &remark::message(&remarks)?)
    })
    .await
}

/// Keeps a fact the agent proposed for the next sessions, or drops it.
pub async fn keep(
    State(app): App,
    Path(id): Path<String>,
    Body(decision): Body<memory::Decision>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| memory::decide(app, id, &decision)).await
}

/// Takes back a message the agent has not read.
pub async fn unsay(
    State(app): App,
    Path(id): Path<String>,
    Body(unread): Body<Unread>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        app.store.change(id, |c| Ok(c.take_back(unread.at)?))
    })
    .await
}

/// Stops what runs to send a message that waits, or the notes left to a work.
pub async fn hurry(
    State(app): App,
    Path(id): Path<String>,
    Body(hurried): Body<Hurried>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| flow::hurry(app, id, hurried.at)).await
}

/// Asks a request again, or something else in its place: what is below it is dropped.
pub async fn replay(
    State(app): App,
    Path(id): Path<String>,
    Body(back): Body<Back>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        let text = back.text.map(|text| named(app, id, &text, &back.files));
        rewind::replay(app, id, back.at, text.transpose()?)
    })
    .await
}

/// Starts a session that holds all up to a message. Answers with the new one.
pub async fn fork(
    State(app): App,
    Path(id): Path<String>,
    Body(back): Body<Back>,
) -> Result<(StatusCode, Json<Value>)> {
    let made = blocking(app, move |app| {
        let made = rewind::fork(app, &id, back.at)?;
        shown(app, &made)
    });
    Ok((StatusCode::CREATED, Json(made.await?)))
}

/// Hands the work over, with a last word or none: asks for a plan.
pub async fn hand_over(
    State(app): App,
    Path(id): Path<String>,
    Body(Leaving { last, flow, again }): Body<Leaving>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        if again {
            return framing::again(app, id);
        }
        let text = last.text.trim();
        if text.is_empty() && last.files.is_empty() {
            return framing::hand_over(app, id, "", &flow);
        }
        framing::hand_over(app, id, &named(app, id, text, &last.files)?, &flow)
    })
    .await
}

/// Takes what the user says of the result of a team: it is good, or parts of it are to do again.
pub async fn judge(
    State(app): App,
    Path(id): Path<String>,
    Body(verdict): Body<Verdict>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        if verdict.good {
            app.store.change(id, |c| Ok(c.agree(now())?))?;
            return mission::file(app, id);
        }
        app.store.change(id, |c| Ok(c.redo(&verdict.redo, now())?))
    })
    .await
}

/// Answers the questions of a plan.
pub async fn answer(
    State(app): App,
    Path(id): Path<String>,
    Body(given): Body<Answers>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        chat::settle(app, id, &given.answers)
    })
    .await
}

/// Starts a prepared session, else approves the plan.
pub async fn start(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, |app, id| {
        if app.store.get(id)?.prepared.is_some() {
            chat::open(app, id)
        } else {
            let team = app.factory.read();
            app.store.change(id, |c| {
                if c.unfinished() {
                    return Ok(c.take_up(now())?);
                }
                if c.flow.is_empty() {
                    return Ok(c.approve(now())?);
                }
                let flow = team.flow(&c.flow)?;
                Ok(c.lend(flow, &team.agents, now())?)
            })
        }
    })
    .await
}

/// Changes what a prepared session starts from.
pub async fn revise(
    State(app): App,
    Path(id): Path<String>,
    Body(to): Body<Revised>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        app.store
            .change(id, |c| Ok(c.revise(to.request, to.knows)?))
    })
    .await
}

/// Deletes a session.
pub async fn remove(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    let done = blocking(app, move |app| {
        library::remove(app, &id)?;
        Ok(json!({}))
    });
    done.await.map(Json)
}

/// Drops the plan.
pub async fn cancel(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, |app, id| {
        app.store.change(id, |c| Ok(c.drop_plan()?))
    })
    .await
}

/// Stops what runs.
pub async fn stop(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, |app, id| flow::stop(app, id)).await
}

/// The user has it before their eyes: what it answered is no longer new.
pub async fn look(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, |app, id| {
        // Said again by each page: nothing is written for it.
        if app.store.get(id)?.unseen() {
            app.store.note(id, |c| {
                c.seen_at = now();
                Ok(())
            })?;
        }
        Ok(())
    })
    .await
}

/// Accepts files, and commits them when asked.
pub async fn accept(
    State(app): App,
    Path(id): Path<String>,
    Body(decision): Body<Decision>,
) -> Result<Json<Accepted>> {
    blocking(app, move |app| accept::accept(app, &id, &decision))
        .await
        .map(Json)
}

/// Drops every change that waits.
pub async fn discard(
    State(app): App,
    Path(id): Path<String>,
    Body(dropped): Body<Dropped>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        accept::discard(app, id, dropped.done)
    })
    .await
}

/// Brings back the changes that were just dropped.
pub async fn restore(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, |app, id| accept::restore(app, id)).await
}

/// Takes back the last files that went in the folder.
pub async fn undo(
    State(app): App,
    Path(id): Path<String>,
    Body(went): Body<Went>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| filed::undo(app, id, &went.filed)).await
}

/// Brings in what the user changed in their folder while files wait.
pub async fn refresh(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, catch_up::begin).await
}

/// Deletes a file of the preview.
pub async fn delete(
    State(app): App,
    Path(id): Path<String>,
    Body(at): Body<At>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| accept::delete(app, id, &at.path)).await
}

/// Has the commit message written.
pub async fn propose(
    State(app): App,
    Path(id): Path<String>,
    Body(_): Body<Value>,
) -> Result<Json<Value>> {
    act(app, id, proposal::begin).await
}

/// Where its app stands, with the end of what it printed.
pub async fn app(State(app): App, Path(id): Path<String>) -> Result<Json<AppView>> {
    let seen = blocking(app, move |app| {
        app.store.get(&id)?;
        Ok(app.apps.look(app, &id))
    });
    seen.await.map(Json)
}

/// Stops or restarts its app.
pub async fn run_app(
    State(app): App,
    Path(id): Path<String>,
    Body(ordered): Body<Ordered>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| match ordered.order {
        Order::Stop => {
            app.apps.stop(id);
            Ok(())
        }
        Order::Restart => app.apps.restart(app, id),
    })
    .await
}

/// Keeps what the user chose.
pub async fn settle(
    State(app): App,
    Path(id): Path<String>,
    Body(settings): Body<Settings>,
) -> Result<Json<Value>> {
    act(app, id, move |app, id| {
        if let Some(group) = &settings.group {
            library::file(app, id, key_of(&app.store.get(id)?), group)?;
        }
        if let Some(above) = &settings.under {
            library::put_under(app, id, above)?;
        }
        if let Some(title) = &settings.title {
            app.store.note(id, |c| Ok(c.rename(title)?))?;
        }
        if let Some(archived) = settings.archived {
            library::archive(app, id, archived)?;
        }
        if let Some(auto_commit) = settings.auto_commit {
            app.store.change(id, |c| {
                if auto_commit && !c.commits_alone() {
                    return Err(ApiError::busy("this work is not committed without you"));
                }
                c.auto_commit = auto_commit;
                Ok(())
            })?;
        }
        if let Some(filing) = settings.filing {
            filing::choose(app, id, filing)?;
        }
        if let Some(leave) = settings.leave {
            machine::leave(app, id, leave)?;
        }
        if let Some(agent) = &settings.agent {
            let host = host::find(agent, &app.factory.read())?;
            app.store.change(id, |c| Ok(c.talk_to(host)?))?;
        }
        if !settings.mind.is_empty() {
            let known = app.models.known();
            let mind = app.store.change(id, |c| {
                if c.is_work() {
                    return Err(ApiError::busy("each agent has its own model, on its page"));
                }
                let mut mind = c.mind.clone();
                mind.change(&settings.mind, &known)?;
                c.keep_mind(mind.clone());
                Ok(mind)
            })?;
            app.models.follow(mind)?;
        }
        Ok(())
    })
    .await
}

/// The text of a message of a conversation, with the files that go with it.
fn named(app: &Fennec, id: &str, words: &str, files: &[String]) -> Result<String> {
    // Only for a conversation there is.
    app.store.get(id)?;
    handed::named(&app.store.copies(id).work(), words, files)
}

/// Does something in a conversation, then answers with what it became.
pub async fn act(
    app: Arc<Fennec>,
    id: String,
    action: impl FnOnce(&Arc<Fennec>, &str) -> Result<()> + Send + 'static,
) -> Result<Json<Value>> {
    let done = blocking(app, move |app| {
        action(app, &id)?;
        shown(app, &id)
    });
    done.await.map(Json)
}

/// A conversation as its page shows it.
fn shown(app: &Fennec, id: &str) -> Result<Value> {
    let c = app.store.get(id)?;
    let copies = app.store.copies(id);
    let pages = pages::made(&c, &copies, app.config.port);
    let library = app.library.read();
    let team = app.factory.read();
    let planned = c.frame.as_ref().filter(|_| c.phase == Phase::Ready);
    // A workflow removed meanwhile: "Go" says so.
    let flow = team.flow(&c.flow).ok().zip(planned);
    let shown = Shown {
        has_task: c.is_work() && app.tasks.read().is_open(id),
        crew: flow.map(|(flow, frame)| Crew::of(flow, &team.agents, &frame.tasks)),
        item: Item::of(&c, accept::place(app, &c), pages.pages.len()),
        group: library.group_of(id),
        groups: library.groups(key_of(&c)),
        above: library.above(id),
        heads: library::heads(app, &library, &c),
        guide: copies.guide(),
        brain: (!c.is_work()).then(|| MindView::of_session(&c.mind, &app.models.known())),
        host: c
            .picks_host()
            .then(|| Host::now(c.host.as_ref(), &app.models.known())),
        context: context::gauge(app, &c),
        filing: filing::of(app, &c).map_or_else(Vec::new, Filing::picks),
        can_always: filing::can_always(app, &c),
        leave: if c.fenced {
            Leave::Fenced.picks()
        } else {
            Vec::new()
        },
        app: pages
            .pages
            .first()
            .filter(|page| page.kind == Kind::App)
            .map(|_| app.apps.look(app, id)),
        pages,
        servers: c
            .source
            .as_deref()
            .map(|project| servers::show(app, project)),
        beside: prepare::beside(app, id),
        live: app.lives.view(id),
        care: (!c.is_work()).then(|| Care::of(&c, is_archived(&c, &library))),
    };
    serde_json::to_value(shown).map_err(|error| ApiError::new(500, error.to_string()))
}

//! The session handlers the dispatcher in `routes` routes to: created, read,
//! written to, replayed, compacted, streamed.

use crate::agent::ports::EventLog;
use crate::agent::workflow::WorkflowJob;
use crate::agents;
use crate::chat;
use crate::domain::agent::{resolve as agent_resolve, starting_mode, switch_to};
use crate::domain::agent_suggestion;
use crate::domain::agents_md;
use crate::domain::attachment::{Attachment, from_data_url};
use crate::domain::audit;
use crate::domain::clock;
use crate::domain::conversation::last_assistant_text;
use crate::domain::event::{DoneReason, Event, QueueMode};
use crate::domain::id::new_id;
use crate::domain::preferences::{ModelRef, ReasoningEffort};
use crate::domain::project::SessionSummary;
use crate::domain::queue;
use crate::domain::replay::replayable;
use crate::domain::rule_bridge;
use crate::domain::session_skills::missed_always_on;
use crate::domain::slash::{TurnInput, resolve};
use crate::domain::task_proposal;
use crate::domain::vision::seen_images;
use crate::domain::workflow::run::{self as run, RunOutcome, Waiting};
use crate::notifier::NotifyingLog;
use crate::skills;
use crate::store::SqliteStore;
use crate::web::App;
use crate::web::http::HttpError;
use crate::web::http::{Request, error, require_project, require_session, send_json};
use crate::web::os::editor;
use crate::web::routes::folder_routes::store_dir;
use crate::web::routes::project_list_routes::project_json;
use crate::web::views::thread_view;
use crate::web::{
    jobs::session_name,
    routes::model_routes,
    routes::workflow_routes,
    turns::Job,
    views::context_view::context_view,
    views::session_usage::{SessionUsageView, call_views},
    views::workflow_usage,
};
use crate::{git, workflows};
use backlog::idea_for_session;
use serde_json::{Value, json};
use std::net::TcpStream;
use std::path::Path;

pub(crate) fn parse_attachments(body: &Value) -> Result<Vec<Attachment>, String> {
    let Some(attachments) = body.get("attachments").filter(|v| !v.is_null()) else {
        return Ok(Vec::new());
    };
    let Some(items) = attachments.as_array() else {
        return Err("attachments must be an array".into());
    };
    if items.len() > 10 {
        return Err("at most 10 attachments".into());
    }
    let mut out = Vec::new();
    for item in items {
        let filename = item["filename"].as_str().unwrap_or("").to_string();
        let data = item["data"].as_str().unwrap_or("");
        out.push(from_data_url(new_id(), filename, data)?);
    }
    Ok(out)
}

pub(crate) fn create_session(
    app: &App,
    req: &Request,
    stream: &mut TcpStream,
) -> Result<(), HttpError> {
    let body = req.json()?;
    let prompt = body["prompt"].as_str().unwrap_or("").trim().to_string();
    let attachments = match parse_attachments(&body) {
        Ok(attachments) => attachments,
        Err(e) => return error(stream, 400, &e),
    };
    let workflow_id = body
        .get("workflowId")
        .and_then(Value::as_str)
        .map(str::to_string);
    let step_by_step = body["stepByStep"].as_bool().unwrap_or(false);
    let worktree = body["worktree"].as_bool().unwrap_or(true);
    if prompt.is_empty() && attachments.is_empty() && workflow_id.is_none() {
        return error(stream, 400, "empty prompt");
    }
    let store = app.store()?;
    let project = if body["projectId"].as_str().unwrap_or("") == chat::ID {
        // The chat's scratch project: its per-session scratch directory is
        // created only when a tool first needs it.
        let dir = chat::workdir(&app.settings.db_path);
        store.chat_project(&dir.display().to_string())?
    } else {
        require_project(&store, body["projectId"].as_str().unwrap_or(""))?
    };
    // A workflow start is validated before the session is created.
    let workflow = match &workflow_id {
        Some(id) => {
            let Some(found) = workflows::find(Path::new(&project.workdir), id) else {
                return error(stream, 404, "no such workflow");
            };
            Some(found)
        }
        None => None,
    };
    let prefs = store.preferences()?;
    let model_ref = match body.get("model") {
        Some(v) if !v.is_null() => {
            let provider = v["provider"].as_str().unwrap_or("").to_string();
            let model = v["model"].as_str().unwrap_or("").to_string();
            if model.is_empty() {
                return error(stream, 400, "model is empty");
            }
            if app.settings.endpoint(&prefs, &provider).is_err() {
                return error(stream, 400, "unknown provider");
            }
            Some(ModelRef { provider, model })
        }
        _ => None,
    };
    if let Err(refusal) = app.settings.require_model(&prefs, model_ref.as_ref()) {
        return error(stream, 409, &refusal);
    }
    let list = agents::discover(Path::new(&project.workdir));
    let mode_event = match starting_mode(&list, body.get("mode").and_then(Value::as_str)) {
        Some(mode) => match switch_to(&list, &[], mode) {
            Ok(event) => event,
            Err(e) => return error(stream, 400, &e),
        },
        None => None,
    };
    let mcp_disabled = crate::web::routes::mcp_routes::disabled_servers(&body["mcpDisabled"]);
    // Untrusted input: anything but a known effort or null is refused.
    let Ok(effort) = serde_json::from_value::<Option<ReasoningEffort>>(body["effort"].clone())
    else {
        return error(stream, 400, "unknown effort");
    };
    let title: String = if prompt.is_empty() {
        attachments
            .first()
            .map(|attachment| attachment.filename.clone())
            .unwrap_or_default()
    } else {
        prompt.chars().take(80).collect()
    };
    let id = store.create_session(&project, &title)?;
    if !prompt.is_empty() {
        session_name::spawn(
            app.settings.clone(),
            app.notifier.clone(),
            id.clone(),
            prompt.clone(),
        );
    }
    append_human_event(app, &store, &id, mode_event)?;
    if let Some(model) = model_ref {
        append_human_event(app, &store, &id, Some(Event::ModelChanged { model }))?;
    }
    if let Some(effort) = effort {
        append_human_event(
            app,
            &store,
            &id,
            Some(Event::EffortChanged {
                effort: Some(effort),
            }),
        )?;
    }
    if let Some(servers) = mcp_disabled {
        append_human_event(app, &store, &id, Some(Event::McpDisabled { servers }))?;
    }
    let session = store.session(&id)?.ok_or("the new session vanished")?;
    match workflow {
        Some(found) => {
            let job = Job::Workflow(WorkflowJob::Start {
                workflow: found.workflow,
                task: prompt,
                step_by_step,
                attachments,
            });
            let place = app.open_place(&store, &session, &project, worktree)?;
            app.turns.start(&id, place, job)?;
        }
        None => {
            let input = resolve(&prompt, &skills::discover(Path::new(&project.workdir)));
            if matches!(input, TurnInput::Compact) && !attachments.is_empty() {
                return error(stream, 400, "/compact takes no attachments");
            }
            let place = app.place(&store, &session, &project)?;
            app.turns
                .start(&id, place, Job::Input(input, attachments))?;
        }
    }
    send_json(stream, 200, &json!({ "id": id }))
}

pub(crate) fn get_session(app: &App, stream: &mut TcpStream, id: &str) -> Result<(), HttpError> {
    let store = app.store()?;
    let (s, p) = app.require_session(id)?;
    let events = store.events(&s.id)?;
    let list = agents::discover(Path::new(&p.workdir));
    let mode = agent_resolve(&list, &events).map(|agent| agent.id.clone());
    let mut v = session_json(app, &s);
    v["project"] = project_json(&p, store_dir(app));
    v["mode"] = json!(mode);
    v["model"] = model_routes::session_model(app, &store, &s.id)?;
    // A workflow step's child whose question the parent's run waits on: the
    // human answers here.
    v["workflowAsks"] = json!(match &s.parent_id {
        Some(parent) => run::waits_on_child(&store.events(parent)?, &s.id),
        None => false,
    });
    // The idea this session frames, so its plan card can mark it ready (or, for a task, apply
    // the plan to its sheet).
    v["idea"] = match idea_for_session(&store.ideas(&p.id)?, &s.id) {
        Some(idea) => {
            json!({ "id": idea.id, "state": idea.state, "hasSheet": idea.sheet.is_some() })
        }
        None => Value::Null,
    };
    // The audit report of the last answer, if it is one: the context panel lists its findings.
    let mut audit_json = json!(audit::parse(&last_assistant_text(&events)));
    if audit_json.is_object() {
        audit_json["taken"] = json!(audit::taken(&events));
    }
    v["audit"] = audit_json;
    // The agent's proposed tasks, with the idea id if the human accepted one.
    v["proposedTasks"] = json!(task_proposal::proposed_tasks(&events));
    // The last answer's AGENTS.md draft, if any, and whether the file exists / was written.
    v["agentsMdDraft"] = match agents_md::draft(&last_assistant_text(&events)) {
        Some(_) => json!({
            "exists": Path::new(&p.workdir).join("AGENTS.md").exists(),
            "written": agents_md::written_since_last_answer(&events),
        }),
        None => Value::Null,
    };
    // The last answer's proposed architecture rules, if any, and whether the human already added them.
    let existing_rules =
        std::fs::read_to_string(Path::new(&p.workdir).join(".agents/architecture"))
            .unwrap_or_default();
    v["ruleProposal"] = match rule_bridge::proposed_lines(&last_assistant_text(&events)) {
        lines if lines.is_empty() => Value::Null,
        lines => json!({
            "lines": rule_bridge::new_lines(&lines, &existing_rules),
            "added": rule_bridge::appended_since_last_answer(&events),
        }),
    };
    // The agent switch suggested in this turn, with the target's display name; dropped if that agent is gone.
    v["agentSuggestion"] = agent_suggestion::last_suggestion(&events)
        .and_then(|s| {
            let target = list.iter().find(|a| a.id == s.agent && !a.subagent)?;
            Some(json!({
                "callId": s.call_id,
                "agent": s.agent,
                "name": target.name,
                "color": target.color,
                "reason": s.reason,
                "brief": s.brief,
            }))
        })
        .unwrap_or(Value::Null);
    let place = app.place(&store, &s, &p)?;
    let ide = store.preferences()?.display.editor;
    let wsl_distro = std::env::var("WSL_DISTRO_NAME").ok();
    // Opens the folder the agent works in (its worktree, else the project) in the chosen IDE.
    v["editorUrl"] = json!(editor::link(
        ide,
        &place.workdir.to_string_lossy(),
        wsl_distro.as_deref()
    ));
    v["worktree"] = match place.worktree {
        Some(wt) => json!({
            "path": wt.path, "branch": wt.branch, "base": wt.base,
            // What the integration would bring: none means nothing to review.
            "commits": wt.branch.strip_prefix("fennec/")
                .and_then(|id| git::branch_stats(Path::new(&p.workdir), id))
                .map_or(0, |stats| stats.commits),
            "editorUrl": editor::link(ide, &wt.path.to_string_lossy(), wsl_distro.as_deref()),
        }),
        None => Value::Null,
    };
    send_json(stream, 200, &v)
}

/// The session's skills folded from its log: loaded so far, those frozen
/// into its prompt as always-on, those still in the model's view, and the
/// always-on ones chosen after its prompt froze. `GET /api/sessions/{id}/skills`.
pub(crate) fn serve_skills(app: &App, stream: &mut TcpStream, id: &str) -> Result<(), HttpError> {
    let store = app.store()?;
    let (_, p) = app.require_session(id)?;
    let skills = skills::discover(Path::new(&p.workdir));
    let folded = app.folded_skills(&store, id, &skills)?;
    let chosen = store.preferences()?.always_on_skills;
    let missed = missed_always_on(&folded, &chosen, &skills);
    send_json(
        stream,
        200,
        &json!({
            "loaded": folded.loaded,
            "active": folded.active,
            "alwaysOn": folded.always_on,
            "missedAlwaysOn": missed
        }),
    )
}

/// The session's pending blocks (approval, waiver, queue) and modified files, folded by the domain.
/// `GET /api/sessions/{id}/thread`.
pub(crate) fn serve_thread(app: &App, stream: &mut TcpStream, id: &str) -> Result<(), HttpError> {
    let store = app.store()?;
    let (session, project) = app.require_session(id)?;
    // Targeted reads: the thread is refetched at each tool call, the whole log need not be decoded.
    let window = store.window(id)?;
    let session_events = store.events_of(id, thread_view::SESSION_KINDS)?;
    let place = app.place(&store, &session, &project)?;
    let workdir = place.workdir.to_string_lossy().into_owned();
    // A removed worktree's paths still name it: they read relative to it too.
    let old_worktree = app
        .worktrees()
        .join(app.root_id(&store, &session)?)
        .to_string_lossy()
        .into_owned();
    let mut view = thread_view::thread_view(&window, &session_events, &[&workdir, &old_worktree]);
    // A live worktree is counted by git, like the integration gate; the calls' tally is the fallback.
    if let Some(wt) = &place.worktree
        && let Some((top, _)) = crate::worktree::top(std::path::Path::new(&project.workdir))
        && let Ok(files) = crate::modified_files::in_worktree(&top, wt)
    {
        view.modified_files = files;
    }
    view.hand_to_backlog(idea_for_session(&store.ideas(&project.id)?, id));
    send_json(
        stream,
        200,
        &serde_json::to_value(view).map_err(|e| e.to_string())?,
    )
}

/// The session's model calls from the usage ledger, which outlives the log.
/// `GET /api/sessions/{id}/usage`.
/// The header's gauge; events from before `compactAt` was recorded fall back
/// to the current settings.
pub(crate) fn serve_context(app: &App, stream: &mut TcpStream, id: &str) -> Result<(), HttpError> {
    let store = app.store()?;
    require_session(&store, id)?;
    let (chosen, _) = model_routes::session_choice(&store, id)?;
    // The context gauge's texts follow the human's display language.
    let preferences = store.preferences()?;
    let lang = preferences.display.language;
    let params = app.settings.llm.for_turn(&preferences, chosen.as_ref());
    let view = context_view(
        &store.events(id)?,
        params.context_window,
        params.compact_at,
        lang,
    );
    send_json(stream, 200, &json!(view))
}

pub(crate) fn serve_vision(app: &App, stream: &mut TcpStream, id: &str) -> Result<(), HttpError> {
    let store = app.store()?;
    require_session(&store, id)?;
    send_json(stream, 200, &json!(seen_images(&store.events(id)?)))
}

pub(crate) fn serve_usage(app: &App, stream: &mut TcpStream, id: &str) -> Result<(), HttpError> {
    let store = app.store()?;
    require_session(&store, id)?;
    let ledger =
        token_usage::Ledger::open(&app.settings.usage_path()).map_err(|e| e.to_string())?;
    let calls = session_rows(&ledger, &store.events(id)?, id)?;
    let filter = token_usage::Filter::default();
    let summary = token_usage::summary_from_rows(&calls, &filter);
    let latest = calls.last().map(|call| token_usage::LatestCall {
        at_ms: call.at_ms,
        model: call.model.clone(),
        prefill_speed: call.prefill_speed,
        generation_speed: call.generation_speed,
    });
    let rows = token_usage::group_rows(&calls, &filter, token_usage::GroupBy::Model);
    // The usage panel's cost text follows the human's display language.
    let preferences = store.preferences()?;
    let lang = preferences.display.language;
    let pricing =
        crate::domain::pricing::priced(&rows, &crate::domain::pricing::prices(&preferences));
    send_json(
        stream,
        200,
        &json!(SessionUsageView::new(
            &summary,
            latest.as_ref(),
            &pricing,
            lang
        )),
    )
}

/// The calls of the session and of its child sessions (verify, review), oldest first.
fn session_rows(
    ledger: &token_usage::Ledger,
    events: &[crate::domain::event::Event],
    id: &str,
) -> Result<Vec<token_usage::CallRow>, String> {
    rows_of(
        ledger,
        std::iter::once(id.to_string()).chain(workflow_usage::child_ids(events)),
    )
}

fn rows_of(
    ledger: &token_usage::Ledger,
    ids: impl IntoIterator<Item = String>,
) -> Result<Vec<token_usage::CallRow>, String> {
    let mut rows = Vec::new();
    for id in ids {
        let filter = token_usage::Filter {
            run_id: Some(id),
            ..Default::default()
        };
        rows.extend(ledger.rows(&filter).map_err(|e| e.to_string())?);
    }
    rows.sort_by_key(|row| (row.at_ms, row.id));
    Ok(rows)
}

pub(crate) fn serve_usage_calls(
    app: &App,
    stream: &mut TcpStream,
    id: &str,
) -> Result<(), HttpError> {
    let store = app.store()?;
    require_session(&store, id)?;
    let events = store.events(id)?;
    let ledger =
        token_usage::Ledger::open(&app.settings.usage_path()).map_err(|e| e.to_string())?;
    let filter = token_usage::Filter {
        run_id: Some(id.to_string()),
        ..Default::default()
    };
    let calls = ledger.calls(&filter).map_err(|e| e.to_string())?;
    // The call lines follow the human's display language.
    let preferences = store.preferences()?;
    let lang = preferences.display.language;
    send_json(stream, 200, &json!(call_views(&events, &calls, lang)))
}

pub(crate) fn serve_usage_workflow(
    app: &App,
    stream: &mut TcpStream,
    id: &str,
) -> Result<(), HttpError> {
    let store = app.store()?;
    require_session(&store, id)?;
    let events = store.events(id)?;
    let ledger =
        token_usage::Ledger::open(&app.settings.usage_path()).map_err(|e| e.to_string())?;
    let mut calls = std::collections::HashMap::new();
    for session in std::iter::once(id.to_string()).chain(workflow_usage::child_ids(&events)) {
        let filter = token_usage::Filter {
            run_id: Some(session.clone()),
            ..Default::default()
        };
        calls.insert(session, ledger.calls(&filter).map_err(|e| e.to_string())?);
    }
    // The workflow usage lines follow the human's display language.
    let preferences = store.preferences()?;
    let lang = preferences.display.language;
    send_json(
        stream,
        200,
        &json!(workflow_usage::workflow_usage(id, &events, &calls, lang)),
    )
}

pub(crate) fn set_session_mode(
    app: &App,
    req: &Request,
    stream: &mut TcpStream,
    id: &str,
) -> Result<(), HttpError> {
    let body = req.json()?;
    let mode = body["mode"].as_str().unwrap_or("").to_string();
    let store = app.store()?;
    let (_, p) = app.require_session(id)?;
    if workflow_routes::waiting_for(app, id)?.is_some() {
        return error(stream, 409, "a workflow is running in this session");
    }
    let list = agents::discover(Path::new(&p.workdir));
    let events = store.events(id)?;
    let event = match switch_to(&list, &events, &mode) {
        Ok(event) => event,
        Err(e) => return error(stream, 400, &e),
    };
    append_human_event(app, &store, id, event)?;
    send_json(stream, 200, &json!({ "mode": mode }))
}

pub(crate) fn send_message(
    app: &App,
    req: &Request,
    stream: &mut TcpStream,
    id: &str,
) -> Result<(), HttpError> {
    let body = req.json()?;
    let content = body["content"].as_str().unwrap_or("").trim().to_string();
    let attachments = match parse_attachments(&body) {
        Ok(attachments) => attachments,
        Err(e) => return error(stream, 400, &e),
    };
    if content.is_empty() && attachments.is_empty() {
        return error(stream, 400, "empty message");
    }
    if let Some(command) = content.strip_prefix('!') {
        if !attachments.is_empty() {
            return error(stream, 400, "a ! command takes no attachments");
        }
        return super::shell_routes::run(app, stream, id, command.trim());
    }
    let store = app.store()?;
    let (session, p) = app.require_session(id)?;
    // Refused before the message is recorded, so the composer keeps the text;
    // `turn_build` refuses the other paths.
    if let Err(refusal) = crate::budget::check(&app.settings, &store, &p.id) {
        return error(stream, 409, &refusal);
    }
    let (chosen, _) = model_routes::session_choice(&store, id)?;
    if let Err(refusal) = app
        .settings
        .require_model(&store.preferences()?, chosen.as_ref())
    {
        return error(stream, 409, &refusal);
    }
    if app.turns.is_running(id) {
        if !attachments.is_empty() {
            return error(stream, 409, "images wait for the end of the turn");
        }
        let queue_id = new_id();
        match app.turns.enqueue(id, || {
            NotifyingLog {
                log: &store,
                notifier: &app.notifier,
            }
            .append(
                id,
                &Event::QueueAdded {
                    queue_id: queue_id.clone(),
                    mode: QueueMode::Asap,
                    content: content.clone(),
                    queued_at: clock::now_ms(),
                },
            )
            .map(|_| ())
        }) {
            Ok(true) => return send_json(stream, 202, &json!({ "queued": queue_id })),
            Ok(false) => {}
            Err(e) => return error(stream, 409, &e),
        }
    }
    let place = app.place(&store, &session, &p)?;
    // While a run is active the typed message answers where it waits.
    if let Some(waiting) = workflow_routes::waiting_for(app, id)? {
        return match waiting {
            Waiting::AgentQuestion => {
                let job = Job::Workflow(WorkflowJob::AgentInput {
                    prompt: content,
                    attachments,
                });
                match app.turns.start(id, place, job) {
                    Ok(()) => send_json(stream, 202, &json!({})),
                    Err(e) => error(stream, 409, &e),
                }
            }
            Waiting::Human => error(stream, 409, "the workflow waits for a choice"),
            Waiting::ChildQuestion => error(
                stream,
                409,
                "a step's agent asked a question: answer it in its session",
            ),
            Waiting::Pause => error(stream, 409, "the workflow is paused: continue or stop it"),
            Waiting::Interrupted => error(
                stream,
                409,
                "the workflow was interrupted: resume or stop it",
            ),
        };
    }
    let input = resolve(&content, &skills::discover(Path::new(&p.workdir)));
    if matches!(input, TurnInput::Compact) && !attachments.is_empty() {
        return error(stream, 400, "/compact takes no attachments");
    }
    match app.turns.start(id, place, Job::Input(input, attachments)) {
        Ok(()) => send_json(stream, 202, &json!({})),
        Err(e) => error(stream, 409, &e),
    }
}

pub(crate) fn cancel_queued(
    app: &App,
    stream: &mut TcpStream,
    id: &str,
    queue_id: &str,
) -> Result<(), HttpError> {
    let store = app.store()?;
    require_session(&store, id)?;
    let events = store.events(id)?;
    if !queue::pending(&events)
        .iter()
        .any(|queued| queued.queue_id == queue_id)
    {
        return error(stream, 404, "no such queued message");
    }
    let log = NotifyingLog {
        log: &store,
        notifier: &app.notifier,
    };
    log.append(
        id,
        &Event::QueueCancelled {
            queue_id: queue_id.to_string(),
        },
    )?;
    send_json(stream, 200, &json!({}))
}

pub(crate) fn replay_message(
    app: &App,
    req: &Request,
    stream: &mut TcpStream,
    id: &str,
) -> Result<(), HttpError> {
    let body = req.json()?;
    let message_id = body["messageId"].as_str().unwrap_or("").to_string();
    let store = app.store()?;
    let (session, p) = app.require_session(id)?;
    if app.turns.is_running(id) {
        return error(stream, 409, "a turn is already running");
    }
    let events = store.events(id)?;
    if replayable(&events, &message_id).is_none() {
        return error(
            stream,
            400,
            "only a message you typed in the current window can be replayed",
        );
    }
    let place = app.place(&store, &session, &p)?;
    match app.turns.start(id, place, Job::Replay(message_id)) {
        Ok(()) => send_json(stream, 202, &json!({})),
        Err(e) => error(stream, 409, &e),
    }
}

/// `POST /api/sessions/{id}/retry`: re-run a turn that ended in an error,
/// with a system-generated continuation prompt.
pub(crate) fn retry_session(app: &App, stream: &mut TcpStream, id: &str) -> Result<(), HttpError> {
    let store = app.store()?;
    let (session, p) = app.require_session(id)?;
    if app.turns.is_running(id) {
        return error(stream, 409, "a turn is already running");
    }
    if workflow_routes::waiting_for(app, id)?.is_some() {
        return error(stream, 409, "a workflow is running in this session");
    }
    let events = store.events(id)?;
    if let Some(state) = run::current_run(&events)
        && matches!(state.finished, Some((RunOutcome::Error, _)))
    {
        return error(
            stream,
            409,
            "the workflow run ended in an error: relaunch it",
        );
    }
    let last = events
        .iter()
        .rfind(|e| matches!(e, Event::ChatDone { .. }))
        .and_then(|e| match e {
            Event::ChatDone { reason, .. } => Some(*reason),
            _ => None,
        });
    if last != Some(DoneReason::Error) {
        return error(stream, 400, "the last turn did not end in an error");
    }
    let place = app.place(&store, &session, &p)?;
    match app.turns.start(id, place, Job::Retry) {
        Ok(()) => send_json(stream, 202, &json!({})),
        Err(e) => error(stream, 409, &e),
    }
}

pub(crate) fn compact_session(
    app: &App,
    stream: &mut TcpStream,
    id: &str,
) -> Result<(), HttpError> {
    let store = app.store()?;
    let (session, p) = app.require_session(id)?;
    if workflow_routes::waiting_for(app, id)?.is_some() {
        return error(stream, 409, "a workflow is running in this session");
    }
    let place = app.place(&store, &session, &p)?;
    match app
        .turns
        .start(id, place, Job::Input(TurnInput::Compact, Vec::new()))
    {
        Ok(()) => send_json(stream, 202, &json!({})),
        Err(e) => error(stream, 409, &e),
    }
}

/// One page of a session's log as JSON, newest-first boundary: the last
/// `limit` events before `before` (the log's end when omitted), ascending.
/// `GET /api/sessions/{id}/events?limit=N&before=M`.
pub(crate) fn serve_events_page(
    app: &App,
    req: &Request,
    stream: &mut TcpStream,
    id: &str,
) -> Result<(), HttpError> {
    let Some(limit) = req.query_param("limit").and_then(|v| v.parse::<u64>().ok()) else {
        return error(stream, 400, "limit is not a number");
    };
    if !(1..=10_000).contains(&limit) {
        return error(stream, 400, "limit must be in 1..=10000");
    }
    let before = req
        .query_param("before")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(u64::MAX);
    let store = app.store()?;
    require_session(&store, id)?;
    let page = store.events_before(id, before, limit)?;
    let out: Vec<Value> = page
        .into_iter()
        .map(|(seq, event)| json!({ "seq": seq, "event": event }))
        .collect();
    send_json(stream, 200, &Value::Array(out))
}

/// The run view, pre-calculated by the server: the run the UI renders as it
/// is, or `null` when the log has no run (every session is asked).
pub(crate) fn serve_run_view(
    app: &App,
    _req: &Request,
    stream: &mut TcpStream,
    id: &str,
) -> Result<(), HttpError> {
    let store = app.store()?;
    require_session(&store, id)?;
    let events = store
        .workflow_run_before(id, u64::MAX)?
        .into_iter()
        .map(|(_, event)| event)
        .collect::<Vec<_>>();
    let Some(view) = crate::web::views::run_view::run_view(&events) else {
        return send_json(stream, 200, &Value::Null);
    };
    send_json(stream, 200, &serde_json::to_value(&view)?)
}

pub(crate) fn session_json(app: &App, s: &SessionSummary) -> Value {
    json!({
        "id": s.id, "title": s.title, "state": s.state(app.turns.is_running(&s.id)),
        "createdAt": s.created_at, "updatedAt": s.updated_at, "parentId": s.parent_id,
        "awaitingIntegration": s.awaiting_integration,
        "linkedProjectId": s.linked_project_id,
    })
}

/// Appends a choice the human made (mode, model, effort) and wakes the session's streams.
pub(crate) fn append_human_event(
    app: &App,
    store: &SqliteStore,
    session_id: &str,
    event: Option<Event>,
) -> Result<(), String> {
    if let Some(event) = event {
        let log = NotifyingLog {
            log: store,
            notifier: &app.notifier,
        };
        log.append(session_id, &event)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::agent::{NEW_SESSION_AGENT, UNNAMED_AGENT, chosen_mode};
    use crate::web::test_support::{app, response};

    fn call(run_id: &str, at_ms: i64) -> token_usage::Call {
        token_usage::Call {
            external_id: None,
            at_ms,
            product: Default::default(),
            group_id: Default::default(),
            group_name: Default::default(),
            run_id: run_id.into(),
            kind: Default::default(),
            model: "model".into(),
            usage: token_usage::Usage {
                prompt_tokens: 1,
                cached_tokens: 0,
                completion_tokens: 1,
            },
            total_secs: 1.0,
            prefill_speed: 1.0,
            generation_speed: 1.0,
            breakdown: Default::default(),
            savings: Default::default(),
            labels: Default::default(),
        }
    }

    #[test]
    fn session_rows_include_child_sessions() {
        let ledger = token_usage::Ledger::open_in_memory().unwrap();
        ledger.record(&call("parent", 2)).unwrap();
        ledger.record(&call("child", 1)).unwrap();
        ledger.record(&call("other", 3)).unwrap();

        let rows = rows_of(&ledger, ["parent".to_string(), "child".to_string()]).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows.iter().map(|row| row.at_ms).collect::<Vec<i64>>(),
            vec![1, 2]
        );
    }

    /// An app on a store directory of its own: the scratch root is `chat/`
    /// next to the database, so a shared `/tmp/chat` would race with other tests.
    fn app_of_its_own() -> (App, std::path::PathBuf) {
        let base = std::env::temp_dir().join(format!("fennec-chat-route-{}", new_id()));
        std::fs::create_dir_all(&base).unwrap();
        (app(base.join("fennec.db")), base)
    }

    /// Creates a chat session from `body` and returns the events its log starts with.
    fn created(app: &App, mut body: Value) -> Vec<Event> {
        body["projectId"] = json!(chat::ID);
        let req = Request {
            method: "POST".into(),
            path: "/api/sessions".into(),
            query: String::new(),
            headers: Vec::new(),
            body: body.to_string().into_bytes(),
        };
        response(|stream| create_session(app, &req, stream).unwrap());
        let store = app.store().unwrap();
        let sessions = store.sessions(Some(chat::ID)).unwrap();
        assert_eq!(sessions.len(), 1);
        store.events(&sessions[0].id).unwrap()
    }

    #[test]
    fn create_session_routes_chat_id_to_the_scratch_project() {
        let (app, base) = app_of_its_own();
        let scratch = chat::workdir(&app.settings.db_path);

        created(&app, json!({ "prompt": "hello" }));

        // The chat project now exists with the scratch workdir and holds a session.
        let chat = app
            .store()
            .unwrap()
            .project(chat::ID)
            .unwrap()
            .expect("chat project created");
        assert_eq!(chat.workdir, scratch.display().to_string());
        // Talking creates nothing on disk: the scratch appears only when a
        // tool first needs it.
        assert!(!scratch.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_session_created_without_an_agent_records_direct() {
        let (app, base) = app_of_its_own();

        let events = created(&app, json!({ "prompt": "hello" }));

        assert_eq!(chosen_mode(&events), Some(NEW_SESSION_AGENT));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_session_created_as_the_unnamed_agent_records_nothing() {
        let (app, base) = app_of_its_own();

        // A log naming no agent already resolves to it: nothing to record.
        let events = created(&app, json!({ "prompt": "hello", "mode": UNNAMED_AGENT }));

        assert_eq!(chosen_mode(&events), None);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_session_created_as_an_unknown_agent_is_refused() {
        let (app, base) = app_of_its_own();
        let req = Request {
            method: "POST".into(),
            path: "/api/sessions".into(),
            query: String::new(),
            headers: Vec::new(),
            body: json!({ "prompt": "hello", "projectId": chat::ID, "mode": "nobody" })
                .to_string()
                .into_bytes(),
        };

        let answer = response(|stream| create_session(&app, &req, stream).unwrap());

        assert!(answer.starts_with("HTTP/1.1 400"), "{answer}");
        assert!(
            app.store()
                .unwrap()
                .sessions(Some(chat::ID))
                .unwrap()
                .is_empty()
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}

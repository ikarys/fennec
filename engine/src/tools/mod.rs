//! What the model can do. A tool is what it is told of it, and what it does.

pub mod args;
pub mod draw;
pub mod edit;
mod files;
mod line;
pub mod read;
pub mod search;
pub mod shell;
#[cfg(test)]
mod testing;
pub mod web;
pub mod write;

use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use fennec_core::step::{Detail, Form, Gave, Shot};
use serde_json::{Value, json};

use crate::protocol::Request;
use crate::tools::args::Args;
use crate::tools::draw::Draw;
use crate::tools::edit::Edit;
use crate::tools::read::Read;
use crate::tools::search::glob::Glob;
use crate::tools::search::grep::Grep;
use crate::tools::shell::Shell;
use crate::tools::web::fetch::Fetch;
use crate::tools::web::search::WebSearch;
use crate::tools::write::Write;

/// One tool.
pub trait Tool {
    /// What the model calls it.
    fn name(&self) -> &'static str;

    /// What the model is told of it.
    fn about(&self) -> &'static str;

    /// What it takes, as a JSON schema.
    fn takes(&self) -> Value;

    /// Uses it. The error is for the model: it says what to do next.
    fn run(&self, args: &Args) -> Result<Output, String>;

    /// The same, while `printed` hears the end of what it prints. Few tools have something to say before they end.
    fn run_aloud(&self, args: &Args, _printed: &mut dyn FnMut(String)) -> Result<Output, String> {
        self.run(args)
    }
}

/// What a tool gives back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Output {
    /// What the model reads.
    pub text: String,
    /// What it sees: a type, like `image/png`, and the picture itself.
    pub picture: Option<(&'static str, Vec<u8>)>,
    /// What it came to.
    pub gave: Gave,
    /// What the user sees of it, when it is not what the model reads.
    pub shown: Option<Detail>,
}

impl Output {
    /// What there is to see of it. `title` is what the tool was used on.
    pub fn detail(&mut self, title: &str) -> Detail {
        let shown = self.shown.take();
        let mut detail = shown.unwrap_or_else(|| Detail::new(Form::Plain, &self.text));
        if let (None, Some((mime, bytes))) = (&detail.picture, &self.picture) {
            detail.picture = Some(shot(mime, bytes));
        }
        title.clone_into(&mut detail.title);
        detail
    }
}

/// A picture, for the user.
fn shot(mime: &str, bytes: &[u8]) -> Shot {
    Shot {
        mime: mime.into(),
        data: STANDARD.encode(bytes),
    }
}

impl From<String> for Output {
    fn from(text: String) -> Self {
        Self {
            text,
            ..Self::default()
        }
    }
}

/// The tools of a turn.
#[derive(Default)]
pub struct Toolbox(Vec<Box<dyn Tool>>);

impl Toolbox {
    /// Puts tools together.
    pub fn new(tools: Vec<Box<dyn Tool>>) -> Self {
        Self(tools)
    }

    /// The tools a request gives. Long outputs are kept in `outputs`.
    pub fn of(request: &Request, outputs: &Path) -> Self {
        let work = || request.work.clone();
        let mut tools: Vec<Box<dyn Tool>> = vec![
            Box::new(Read {
                work: work(),
                sees: request.model.sees,
            }),
            Box::new(Write { work: work() }),
            Box::new(Edit { work: work() }),
            Box::new(Grep { work: work() }),
            Box::new(Glob { work: work() }),
            Box::new(WebSearch::default()),
            Box::new(Fetch::new(outputs)),
            Box::new(Draw {
                work: work(),
                server: request.pictures.clone(),
                sees: request.model.sees,
            }),
        ];
        if request.shell {
            tools.push(Box::new(Shell::new(&request.work, outputs)));
        }
        Self(tools)
    }

    /// What the model is told of them, in the form of the chat API.
    pub fn described(&self) -> Value {
        let tools = self.0.iter();
        tools
            .map(|tool| {
            json!({
                "type": "function",
                "function": { "name": tool.name(), "description": tool.about(), "parameters": tool.takes() },
            })
        }).collect()
    }

    /// Uses the tool of this name. `printed` hears the end of what it prints, while it runs.
    pub fn run(
        &self,
        name: &str,
        args: &Args,
        printed: &mut dyn FnMut(String),
    ) -> Result<Output, String> {
        match self.0.iter().find(|tool| tool.name() == name) {
            Some(tool) => tool.run_aloud(args, printed),
            None => {
                let names: Vec<&str> = self.0.iter().map(|tool| tool.name()).collect();
                Err(format!(
                    "There is no tool named {name}. The tools are: {}.",
                    names.join(", ")
                ))
            }
        }
    }
}

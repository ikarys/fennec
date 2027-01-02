//! A file the user opens: its changes, or only what is new to them.

use std::path::Path;

use fennec_core::changes::unified;
use fennec_core::conversation::Conversation;
use fennec_core::reading::Since;
use fennec_core::view::pick::Pick;
use serde::Serialize;

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::review::diff::{BINARY, stamp, text};
use crate::workspace::copies::Copies;

/// The changes of a file.
#[derive(Debug, Serialize)]
pub struct Opened {
    /// The lines that changed.
    diff: String,
    /// From when on they can be shown, empty when there is no choice.
    since: Vec<Pick>,
}

impl Opened {
    /// All that changed, without a choice.
    pub const fn whole(diff: String) -> Self {
        Self {
            diff,
            since: Vec::new(),
        }
    }
}

/// Opens a file that waits. From then on, the user has read it as it is.
pub fn open(app: &Fennec, id: &str, path: &str, asked: Option<Since>) -> Result<Opened> {
    let c = app.store.get(id)?;
    if !c.pending.iter().any(|change| change.path == path) {
        return Err(ApiError::missing("This file is no longer waiting"));
    }
    let copies = app.store.copies(id);
    // The stamp first: what is written meanwhile is then still to be read.
    let stamp = stamp(&copies.work().join(path));
    let (start, now) = (
        text(&copies.base().join(path)),
        text(&copies.work().join(path)),
    );
    let again = remember(app, &c, path, stamp, now.as_deref());
    let (Some(start), Some(now)) = (start, now) else {
        return Ok(Opened::whole(BINARY.into()));
    };
    let mut others: Vec<(Since, String)> = Vec::new();
    let read = again.then(|| known(&copies.reading_before(path))).flatten();
    let request = at_request(&c, &copies, path);
    for (since, then) in [(Since::Reading, read), (Since::Request, request)] {
        // One that shows nothing, or the same as another, is no choice.
        if let Some(then) = then
            && then != now
            && then != start
            && others.iter().all(|(_, other)| *other != then)
        {
            others.push((since, then));
        }
    }
    let names: Vec<Since> = others.iter().map(|(since, _)| *since).collect();
    let on = Since::chosen(asked, &names);
    let from = others.iter().find(|(since, _)| *since == on);
    Ok(Opened {
        diff: unified(path, from.map_or(&start, |(_, then)| then), &now),
        since: Since::picks(on, &names),
    })
}

/// Notes that the user read a file. Tells whether they had read another content of it.
fn remember(app: &Fennec, c: &Conversation, path: &str, stamp: u64, now: Option<&str>) -> bool {
    if let Some(reading) = c.readings.get(path).filter(|last| last.stamp == stamp) {
        return reading.again;
    }
    let copies = app.store.copies(&c.id);
    let noted = app.store.note(&c.id, |c| {
        // Another page may have opened it meanwhile.
        let known = c.readings.get(path).is_some_and(|last| last.stamp == stamp);
        let reading = c.read(path, stamp);
        if !known {
            copies.keep_reading(path, now.unwrap_or_default(), reading.again)?;
        }
        Ok(reading.again)
    });
    // The changes are worth more than the memory of having read them.
    noted.unwrap_or(false)
}

/// The text of a file at the last request.
fn at_request(c: &Conversation, copies: &Copies, path: &str) -> Option<String> {
    copies
        .at(&c.last_request()?.files, path)
        .map_or_else(|| Some(String::new()), |there| text(&there))
}

/// A text that was kept, `None` when there is none.
fn known(path: &Path) -> Option<String> {
    path.exists().then(|| text(path)).flatten()
}

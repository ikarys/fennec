//! What each project took: added up as turns end, so that a session can go without its count.

use fennec_core::conversation::Conversation;
use fennec_core::view::entry::key_of;

use crate::error::Result;
use crate::fennec::Fennec;
use crate::store::now;

/// Counts a turn that started at `asked`, for the project of its conversation.
pub fn count(app: &Fennec, c: &mut Conversation, asked: f64) {
    let took = ((now() - asked).max(0.0) * 1000.0) as u64;
    let (spent, counted) = c.spent_since(took);
    let added = app.totals.change(|totals| {
        totals.add(key_of(c), spent);
        Ok(())
    });
    // What could not be written is no reason to lose the turn: its tokens are counted with the next one.
    if added.is_ok() {
        c.counted = Some(counted);
    }
}

/// Counts the conversations that are older than the totals, once each. The time of their answers is the one they kept.
pub fn catch_up(app: &Fennec) -> Result<()> {
    let old = app.store.pick(|c| {
        let took = c.messages.iter().filter_map(|message| message.took);
        let (spent, counted) = c.spent_since(took.map(|took| took.ms).sum());
        let waits = c.counted.is_none() && spent != Default::default();
        waits.then(|| (c.id.clone(), key_of(c).to_owned(), spent, counted))
    });
    app.totals.change(|totals| {
        for (_, project, spent, _) in &old {
            totals.add(project, *spent);
        }
        Ok(())
    })?;
    for (id, _, _, counted) in old {
        app.store.note(&id, |c| {
            c.counted = Some(counted);
            Ok(())
        })?;
    }
    Ok(())
}

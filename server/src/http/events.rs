//! Tells an open page what changed, as it happens.

use std::convert::Infallible;
use std::sync::Arc;

use axum::extract::State;
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::Stream;
use futures_util::stream::unfold;

use crate::fennec::Fennec;

/// The changes, from now on. A page that missed some is only told to look again: it reads everything anyway.
pub async fn listen(
    State(app): State<Arc<Fennec>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let changes = unfold(app.store.events.listen(), async |mut listener| {
        use tokio::sync::broadcast::error::RecvError;
        let event = match listener.recv().await {
            Ok(change) => Event::default().json_data(change).unwrap_or_default(),
            Err(RecvError::Lagged(_)) => Event::default().data("{}"),
            Err(RecvError::Closed) => return None,
        };
        Some((Ok(event), listener))
    });
    Sse::new(changes).keep_alive(KeepAlive::default())
}

//! What the projects took, over a period.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Query, State};
use fennec_core::view::insight::{Insight, Look};

use crate::days;
use crate::error::Result;
use crate::fennec::Fennec;
use crate::http::blocking;

/// What was spent in the period and the project that are looked at.
pub async fn show(
    State(app): State<Arc<Fennec>>,
    Query(look): Query<Look>,
) -> Result<Json<Insight>> {
    let built = blocking(app, move |app| {
        let lines = app.ledger.lines()?;
        let first = lines.iter().map(|line| line.at).reduce(f64::min);
        let slots = days::slots(look.period, first, &jiff::Zoned::now());
        Ok(Insight::of(&lines, &look, &slots))
    });
    built.await.map(Json)
}

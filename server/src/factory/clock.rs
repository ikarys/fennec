//! When an agent wakes up, on the clock of this machine.

use fennec_core::factory::agent::{Agent, Wake};
use fennec_core::view::factory::Calendar;
use jiff::civil::Weekday;
use jiff::{Span, Timestamp, ToSpan, Zoned};

/// An instant kept in Unix seconds, on the clock of this machine.
pub fn local(seconds: f64) -> Zoned {
    // Tenths of a second do not matter, and a reading out of range is the start of time.
    #[allow(clippy::cast_possible_truncation)]
    let instant = Timestamp::from_second(seconds as i64).unwrap_or_default();
    instant.to_zoned(jiff::tz::TimeZone::system())
}

/// The first time it wakes up after an instant. `None` when no clock wakes it.
fn next(wake: Wake, after: &Zoned) -> Option<Zoned> {
    let at = |hour: i8, step: Span| -> Option<Zoned> {
        let mut found = after
            .date()
            .at(hour, 0, 0, 0)
            .to_zoned(after.time_zone().clone())
            .ok()?;
        while found <= *after || (wake == Wake::Monday && found.weekday() != Weekday::Monday) {
            found = found.checked_add(step).ok()?;
        }
        Some(found)
    };
    match wake {
        Wake::Work | Wake::Commit => None,
        Wake::Quarter => after.checked_add(15.minutes()).ok(),
        Wake::Night => at(2, 1.day()),
        Wake::Monday => at(8, 1.day()),
    }
}

/// Its time has come, once even when it was missed several times.
pub fn due(agent: &Agent, now: &Zoned) -> bool {
    let next = next(
        agent.wake,
        &local(agent.woken).with_time_zone(now.time_zone().clone()),
    );
    next.is_some_and(|next| next <= *now)
}

/// When each agent wakes up next, in words.
pub fn calendar(agents: &[Agent], now: &Zoned) -> Calendar {
    let label = |agent: &Agent| {
        if agent.wake == Wake::Commit {
            return Some("Next commit".to_owned());
        }
        // One that is late waits for the user: it comes back at its next time.
        let since = local(agent.woken).with_time_zone(now.time_zone().clone());
        let next = next(agent.wake, &since).filter(|next| next > now);
        let next = next.or_else(|| self::next(agent.wake, now))?;
        let soon = next.duration_since(now).as_hours() < 24;
        let shown = next.strftime(if soon { "%H:%M" } else { "%a %H:%M" });
        Some(shown.to_string())
    };
    let awake = agents.iter().filter(|agent| agent.on);
    awake
        .filter_map(|agent| Some((agent.id.clone(), label(agent)?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Tuesday afternoon.
    fn now() -> Zoned {
        "2026-12-29T17:30:00+01:00[Europe/Paris]".parse().unwrap()
    }

    #[allow(clippy::cast_precision_loss)]
    fn agent(wake: Wake, woken: &Zoned) -> Agent {
        Agent {
            id: "a1".into(),
            on: true,
            wake,
            woken: woken.timestamp().as_second() as f64,
            ..Agent::default()
        }
    }

    fn label(wake: Wake) -> Option<String> {
        calendar(&[agent(wake, &now())], &now()).remove("a1")
    }

    #[test]
    fn the_next_time_is_said_as_one_reads_it() {
        assert_eq!(label(Wake::Work), None);
        assert_eq!(label(Wake::Commit).unwrap(), "Next commit");
        assert_eq!(label(Wake::Quarter).unwrap(), "17:45");
        assert_eq!(label(Wake::Night).unwrap(), "02:00");
        assert_eq!(label(Wake::Monday).unwrap(), "Mon 08:00");
    }

    #[test]
    fn a_time_comes_once_and_a_missed_one_is_not_lost() {
        let at = |wake, hours: i64| due(&agent(wake, &now()), &(&now() + hours.hours()));
        assert!(!at(Wake::Quarter, 0) && at(Wake::Quarter, 1));
        assert!(!at(Wake::Night, 8) && at(Wake::Night, 9) && at(Wake::Night, 100));
        assert!(!at(Wake::Monday, 24 * 5) && at(Wake::Monday, 24 * 6));
        assert!(!at(Wake::Work, 1000) && !at(Wake::Commit, 1000));
    }

    #[test]
    fn who_is_late_or_rests_says_nothing_wrong() {
        let mut late = agent(Wake::Night, &(&now() - 72.hours()));
        let shown = calendar(std::slice::from_ref(&late), &now());
        assert_eq!(shown["a1"], "02:00");
        late.on = false;
        assert!(calendar(&[late], &now()).is_empty());
    }
}

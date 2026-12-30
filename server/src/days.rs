//! The days the user names in a search, on the clock of this machine.

use std::ops::Range;

use fennec_core::text::plain;
use fennec_core::view::search::Search;
use jiff::civil::Date;
use jiff::{ToSpan, Zoned};

/// Takes the days out of the words of a search. What is not a day stays a word.
pub fn read(mut search: Search, now: &Zoned) -> Search {
    let mut words = Vec::new();
    for word in search.find.split_whitespace() {
        match day(&plain(word), now.date()).and_then(|day| seconds(day, now)) {
            Some(day) => search.days.push(day),
            None => words.push(word),
        }
    }
    search.find = words.join(" ");
    search
}

/// The day a word names: `today`, `yesterday`, `28/12`, `28/12/2026` or `2026-12-28`.
fn day(word: &str, today: Date) -> Option<Date> {
    match word {
        "today" | "aujourd'hui" => return Some(today),
        "yesterday" | "hier" => return today.yesterday().ok(),
        _ => {}
    }
    if word.contains('-') {
        // Nothing but a full date: the crate reads more than that.
        return (word.len() == 10).then(|| word.parse().ok())?;
    }
    let mut parts = word.split('/').map(str::parse::<i16>);
    let (day, month) = (parts.next()?.ok()?, parts.next()?.ok()?);
    let (day, month) = (day.try_into().ok()?, month.try_into().ok()?);
    let year = parts.next().transpose().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let Some(year) = year else {
        // The last one there was. A 29 February can be eight years away.
        let mut years = (0..=8).map(|ago| Date::new(today.year() - ago, month, day));
        return years.find_map(|date| date.ok().filter(|date| *date <= today));
    };
    let year = if year < 100 { 2000 + year } else { year };
    Date::new(year, month, day).ok()
}

/// From the first second of a day to the first one of the next.
fn seconds(day: Date, now: &Zoned) -> Option<Range<f64>> {
    let start = |day: Date| {
        let start = day.to_zoned(now.time_zone().clone()).ok()?;
        Some(start.timestamp().as_duration().as_secs_f64())
    };
    Some(start(day)?..start(day.checked_add(1.day()).ok()?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_read_in_every_way_it_is_written() {
        let today = "2026-03-02".parse().unwrap();
        for (word, date) in [
            ("today", Some("2026-03-02")),
            ("aujourd'hui", Some("2026-03-02")),
            ("yesterday", Some("2026-03-01")),
            ("hier", Some("2026-03-01")),
            ("1/3", Some("2026-03-01")),
            // The last one there was.
            ("28/12", Some("2025-12-28")),
            ("29/2", Some("2024-02-29")),
            ("28/12/2024", Some("2024-12-28")),
            ("28/12/24", Some("2024-12-28")),
            ("2025-12-28", Some("2025-12-28")),
            ("31/2", None),
            ("45/13", None),
            ("1/2/3/4", None),
            ("src/main", None),
            ("1/", None),
            ("re-run", None),
            ("two-digits", None),
            ("3", None),
        ] {
            let date = date.map(|date| date.parse().unwrap());
            assert_eq!(day(word, today), date, "{word}");
        }
    }

    #[test]
    fn days_leave_the_words_and_last_as_long_as_the_clock_says() {
        // The clocks went back that day.
        let now: Zoned = "2026-10-25T12:00[Europe/Paris]".parse().unwrap();
        let search = Search {
            find: " gratin Today  45/13 HIER".into(),
            ..Search::default()
        };
        let read = read(search, &now);
        assert_eq!(read.find, "gratin 45/13");
        let hours: Vec<f64> = read
            .days
            .iter()
            .map(|day| (day.end - day.start) / 3600.0)
            .collect();
        assert_eq!(hours, [25.0, 24.0]);
        assert!(read.days[0].contains(&now.timestamp().as_duration().as_secs_f64()));
    }
}

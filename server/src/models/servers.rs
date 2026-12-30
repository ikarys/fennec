//! The model servers Fennec was given. Each one loads and stops its models as it likes: a request names its model, and
//! that is all it takes.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use fennec_core::view::models::Trouble;

use crate::models::chosen::Given;
use crate::models::listed::{self, Served};
use crate::models::provider::Provider;
use crate::store::lock;

/// How long a server that gave no list is left alone. Under WSL, asking a closed port takes a while each time.
const LEFT_ALONE: Duration = Duration::from_secs(10);
/// How long the list of a server of the Internet holds: it is long, slow to come, and tells nothing of what runs.
const HOLDS: Duration = Duration::from_secs(600);

/// The ones that were asked since the start, by address.
#[derive(Debug, Default)]
pub struct Servers {
    /// Each one, with what it said.
    known: Mutex<BTreeMap<String, Arc<Server>>>,
}

/// One server.
#[derive(Debug)]
struct Server {
    /// Where it is, and what opens it.
    provider: Provider,
    /// What it said last.
    last: Mutex<Last>,
}

/// What a server said last.
#[derive(Debug, Default)]
struct Last {
    /// When it was asked.
    at: Option<Instant>,
    /// Why it gave no list then.
    trouble: Option<Trouble>,
    /// Its models. They stay known when it leaves: another one never answers in the place of the one that was chosen.
    models: Vec<Served>,
}

impl Last {
    /// Whether it still holds, for a server that is on the Internet or not.
    fn holds(&self, away: bool) -> bool {
        let long = match (self.trouble, away) {
            (Some(_), _) => LEFT_ALONE,
            (None, true) => HOLDS,
            (None, false) => return false,
        };
        self.at.is_some_and(|at| at.elapsed() < long)
    }
}

impl Server {
    /// Its models now, and why it gave no list.
    fn models(&self) -> (Vec<Served>, Option<Trouble>) {
        let mut last = lock(&self.last);
        if !last.holds(self.provider.is_away()) {
            match self.ask() {
                Ok(models) => (last.models, last.trouble) = (models, None),
                Err(trouble) => {
                    last.trouble = Some(trouble);
                    last.models.iter_mut().for_each(|one| one.known.up = false);
                }
            }
            last.at = Some(Instant::now());
        }
        (last.models.clone(), last.trouble)
    }

    /// Asks for its list.
    fn ask(&self) -> Result<Vec<Served>, Trouble> {
        let url = &self.provider.url;
        let answer = listed::list(self.provider.caller(), url)?;
        let lines = answer["data"].as_array().ok_or(Trouble::NoList)?.iter();
        Ok(lines.filter_map(|line| listed::read(url, line)).collect())
    }
}

/// What a server gives now.
#[derive(Debug, Default)]
pub struct Shown {
    /// Its models, as the user calls them.
    pub models: Vec<Served>,
    /// Why it gave no list.
    pub trouble: Option<Trouble>,
}

impl Servers {
    /// What each one gives now, asked at the same time. `hidden` are the models the user took out.
    pub fn shown(&self, given: &Given, hidden: &BTreeSet<String>) -> Vec<Shown> {
        let servers: Vec<_> = given.servers.iter().map(|one| self.at(one)).collect();
        let told: Vec<_> = thread::scope(|scope| {
            let asked = servers.iter().map(|one| scope.spawn(|| one.models()));
            let asked: Vec<_> = asked.collect();
            let told = asked.into_iter().map(|one| one.join().unwrap_or_default());
            told.collect()
        });
        let of = |(provider, (listed, trouble)): (&Provider, (_, Option<Trouble>))| {
            let up = trouble != Some(Trouble::Silent);
            let mut models = provider.models(listed, up, hidden);
            if !given.image_model.is_empty() {
                // The user says which one makes pictures: it is that one, and it does nothing else.
                for one in &mut models {
                    one.draws = one.known.id == given.image_model;
                    one.talks &= !one.draws;
                }
            }
            Shown { models, trouble }
        };
        given.servers.iter().zip(told).map(of).collect()
    }

    /// Has a server asked again at the next look, whatever it said.
    pub fn ask_again(&self, url: &str) {
        if let Some(server) = lock(&self.known).get(url) {
            lock(&server.last).at = None;
        }
    }

    /// A server. One that is opened another way has everything to say again.
    fn at(&self, provider: &Provider) -> Arc<Server> {
        let mut known = lock(&self.known);
        let kept = known.get(&provider.url);
        if let Some(kept) = kept.filter(|one| one.provider.key == provider.key) {
            return Arc::clone(kept);
        }
        let new = Arc::new(Server {
            provider: provider.clone(),
            last: Mutex::default(),
        });
        known.insert(provider.url.clone(), Arc::clone(&new));
        new
    }
}

/// Which server gives each name: the first that offers it, else the first that has it.
pub fn givers(shown: &[Shown]) -> BTreeMap<&str, usize> {
    let mut givers = BTreeMap::new();
    let mut offered = BTreeSet::new();
    for (at, server) in shown.iter().enumerate() {
        for Served { known, .. } in &server.models {
            let id = known.id.as_str();
            if !known.hidden && offered.insert(id) {
                givers.insert(id, at);
            } else {
                givers.entry(id).or_insert(at);
            }
        }
    }
    givers
}

/// Puts the lists together. A name is given once.
pub fn together(shown: &[Shown]) -> Vec<Served> {
    let givers = givers(shown);
    let mut all = Vec::new();
    for (at, server) in shown.iter().enumerate() {
        let mine = |one: &&Served| givers.get(one.known.id.as_str()) == Some(&at);
        all.extend(server.models.iter().filter(mine).cloned());
    }
    // A server that gives a name twice only counts once.
    let mut names = BTreeSet::new();
    all.retain(|one| names.insert(one.known.id.clone()));
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// What a server gives. The names after a `-` are not offered.
    fn shown(url: &str, ids: &[&str]) -> Shown {
        let read = |id: &&str| {
            let name = id.trim_start_matches('-');
            let mut one = listed::read(url, &json!({ "id": name })).unwrap();
            one.known.hidden = name != *id;
            one
        };
        Shown {
            models: ids.iter().map(read).collect(),
            trouble: None,
        }
    }

    /// Each name, with who gives it.
    fn told(shown: &[Shown]) -> Vec<(String, String)> {
        let all = together(shown).into_iter();
        all.map(|one| (one.model.id, one.model.url)).collect()
    }

    fn pair(id: &str, url: &str) -> (String, String) {
        (id.into(), url.into())
    }

    #[test]
    fn a_name_two_servers_have_is_given_by_the_first() {
        let all = told(&[shown("a", &["one", "one"]), shown("b", &["one", "two"])]);
        assert_eq!(all, [pair("one", "a"), pair("two", "b")]);
    }

    #[test]
    fn a_server_that_does_not_offer_a_name_leaves_it_to_another() {
        let all = told(&[shown("a", &["-one", "-two"]), shown("b", &["one", "-two"])]);
        assert_eq!(all, [pair("two", "a"), pair("one", "b")]);
    }

    #[test]
    fn a_list_holds_for_a_while_only_when_it_comes_from_the_internet() {
        let last = |ago: u64, trouble| Last {
            at: Instant::now().checked_sub(Duration::from_secs(ago)),
            trouble,
            models: Vec::new(),
        };
        assert!(!last(1, None).holds(false), "what is loaded changes");
        assert!(last(300, None).holds(true) && !last(601, None).holds(true));
        for away in [true, false] {
            assert!(last(1, Some(Trouble::Silent)).holds(away));
            assert!(!last(11, Some(Trouble::Silent)).holds(away));
        }
        assert!(!Last::default().holds(true));
    }

    #[test]
    fn without_a_server_there_is_nothing() {
        let shown = Servers::default().shown(&Given::default(), &BTreeSet::new());
        assert!(shown.is_empty() && together(&shown).is_empty());
    }
}

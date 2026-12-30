//! The model servers Fennec was given. Each one loads and stops its models as it likes: a request names its model, and
//! that is all it takes.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::engine::model::{Model, Status};
use crate::http_json;
use crate::models::listed::{self, Served};
use crate::store::lock;

/// How long a server that did not answer is left alone. Under WSL, asking a closed port takes a while each time.
const LEFT_ALONE: Duration = Duration::from_secs(10);

/// All of them.
#[derive(Debug, Default)]
pub struct Servers {
    /// Each one, in the order it was given.
    all: Vec<Server>,
    /// The model that makes pictures, when its server cannot tell. "" for none.
    image_model: String,
    /// How many tokens a model holds, when its server does not say.
    context: Option<u64>,
}

/// One server.
#[derive(Debug)]
struct Server {
    /// Address of its API.
    url: String,
    /// What it said last.
    last: Mutex<Last>,
}

/// What a server said last.
#[derive(Debug, Default)]
struct Last {
    /// Since when it does not answer.
    silent: Option<Instant>,
    /// Its models. They stay known when it leaves: another one never answers in the place of the one that was chosen.
    models: Vec<Served>,
}

impl Server {
    /// Its models now.
    fn models(&self) -> Vec<Served> {
        let mut last = lock(&self.last);
        if last
            .silent
            .is_none_or(|since| since.elapsed() >= LEFT_ALONE)
        {
            if let Some(models) = self.ask() {
                *last = Last {
                    silent: None,
                    models,
                };
            } else {
                last.silent = Some(Instant::now());
                last.models.iter_mut().for_each(|one| one.known.up = false);
            }
        }
        last.models.clone()
    }

    /// Asks for its list. `None` when it does not answer.
    fn ask(&self) -> Option<Vec<Served>> {
        let answer = http_json::get(&format!("{}/models", self.url))?;
        let lines = answer["data"].as_array()?.iter();
        Some(
            lines
                .filter_map(|line| listed::read(&self.url, line))
                .collect(),
        )
    }
}

impl Servers {
    /// The ones of the settings.
    pub fn new(config: &Config) -> Self {
        let server = |url: &String| Server {
            url: url.trim_end_matches('/').into(),
            last: Mutex::default(),
        };
        Self {
            all: config.servers.iter().map(server).collect(),
            image_model: config.image_model.clone(),
            context: config.context,
        }
    }

    /// The models that answer in words.
    pub fn talking(&self) -> Vec<Served> {
        let mut models = self.models();
        models.retain(|one| one.talks);
        models
    }

    /// The model that makes pictures: one that is loaded, else one that can be.
    pub fn drawing(&self) -> Option<Model> {
        let mut models = self.models();
        models.retain(|one| one.draws);
        let up = models.iter().position(|one| one.known.up);
        (!models.is_empty()).then(|| models.swap_remove(up.unwrap_or(0)).model)
    }

    /// What the server of a model says of it, completed by the settings.
    pub fn status(&self, model: &Model) -> Status {
        let status = model.status();
        let context = status.context.or(self.context);
        status.holding(context)
    }

    /// Everything they give now, asked at the same time.
    fn models(&self) -> Vec<Served> {
        let lists = thread::scope(|scope| {
            let asked = self.all.iter().map(|one| scope.spawn(|| one.models()));
            let asked: Vec<_> = asked.collect();
            let told = asked.into_iter().map(|one| one.join().unwrap_or_default());
            told.collect()
        });
        together(lists, &self.image_model)
    }
}

/// Puts the lists together. A name is given once, by the first server that has it. When the user says which model makes
/// pictures, it is that one and it does nothing else.
fn together(lists: Vec<Vec<Served>>, image_model: &str) -> Vec<Served> {
    let (mut all, mut names) = (Vec::new(), BTreeSet::new());
    for mut one in lists.into_iter().flatten() {
        if !names.insert(one.known.id.clone()) {
            continue;
        }
        if !image_model.is_empty() {
            one.draws = one.known.id == image_model;
            one.talks &= !one.draws;
        }
        all.push(one);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list(url: &str, ids: &[&str]) -> Vec<Served> {
        let read = |id: &&str| listed::read(url, &json!({ "id": id })).unwrap();
        ids.iter().map(read).collect()
    }

    #[test]
    fn a_name_two_servers_have_is_given_by_the_first() {
        let lists = vec![
            list("http://a", &["one"]),
            list("http://b", &["one", "two"]),
        ];
        let all = together(lists, "");
        let told: Vec<_> = all
            .iter()
            .map(|one| (one.model.id.as_str(), one.model.url.as_str()))
            .collect();
        assert_eq!(told, [("one", "http://a"), ("two", "http://b")]);
    }

    #[test]
    fn the_user_says_which_one_makes_pictures() {
        let all = together(vec![list("", &["chat", "sd-cpp-local"])], "sd-cpp-local");
        let told: Vec<_> = all.iter().map(|one| (one.talks, one.draws)).collect();
        assert_eq!(told, [(true, false), (false, true)]);
    }

    #[test]
    fn without_a_server_there_is_nothing() {
        let none = Servers::default();
        assert!(none.talking().is_empty());
        assert_eq!(none.drawing(), None);
    }
}

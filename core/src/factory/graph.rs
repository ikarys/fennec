//! A workflow as a graph: links hand the work forward, a refusal sends it back to an earlier step.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::plan::Task;

/// The request, where every work starts.
pub const START: &str = "start";
/// The user's decision, where every work ends.
pub const END: &str = "end";
/// The user, as who does a step.
pub const ME: &str = "me";
/// Room between two columns.
const GAP: i32 = 32;
/// Room between two rows.
const ROW: i32 = 46;

/// A step, or one of the two ends.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Node {
    /// Unique in its graph.
    pub id: String,
    /// The agent who does it, `ME` for the user, "" for the two ends.
    pub who: String,
    /// What it does with the work.
    pub does: String,
    /// It is done once for each part of the plan.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub each: bool,
    /// The part it is about, once the steps are written out for each of them; "" otherwise.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub part: String,
    /// Where it is on the canvas, from the left.
    pub x: i32,
    /// Where it is on the canvas, from the top.
    pub y: i32,
}

/// A link between two steps.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Edge {
    /// The step it leaves.
    pub from: String,
    /// The step it reaches.
    pub to: String,
    /// It carries what is refused, not what is done.
    pub back: bool,
}

/// The steps and their links. Links forward never make a loop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graph {
    /// Every step, and the two ends.
    pub nodes: Vec<Node>,
    /// Every link.
    pub edges: Vec<Edge>,
}

impl Node {
    /// A step, at no place yet.
    pub fn step(id: &str, who: &str, does: &str) -> Self {
        Self {
            id: id.into(),
            who: who.into(),
            does: does.into(),
            ..Self::default()
        }
    }

    /// The same step, for one part.
    fn of_part(&self, part: &str) -> Self {
        Self {
            id: format!("{}.{part}", self.id),
            part: part.into(),
            ..self.clone()
        }
    }

    /// The id it has where the user drew it.
    pub fn drawn(&self) -> &str {
        let own = self.id.strip_suffix(&self.part);
        let own = own.filter(|_| !self.part.is_empty());
        own.and_then(|id| id.strip_suffix('.')).unwrap_or(&self.id)
    }

    /// Its width and height on the canvas.
    pub fn size(&self) -> (i32, i32) {
        match self.id.as_str() {
            START => (126, 44),
            END => (116, 44),
            _ => (154, 94),
        }
    }

    /// Its middle, from the top.
    fn middle(&self) -> i32 {
        self.y + self.size().1 / 2
    }

    /// Its right side.
    fn right(&self) -> i32 {
        self.x + self.size().0
    }
}

impl Default for Graph {
    fn default() -> Self {
        let end = |id| Node::step(id, "", "");
        let mut graph = Self {
            nodes: vec![end(START), end(END)],
            edges: Vec::new(),
        };
        graph.link(START, END);
        graph.tidy();
        graph
    }
}

impl Graph {
    /// Steps one after the other. Each names the step that gets back what it refuses, "" for none.
    pub fn line(steps: &[(Node, &str)]) -> Self {
        let mut graph = Self::default();
        let mut last = START.to_owned();
        for (step, back) in steps {
            graph.insert(step.clone(), &[last], &[END.into()]);
            graph.refuse(&step.id, back);
            last = step.id.clone();
        }
        graph.tidy();
        graph
    }

    /// The step with this id.
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// The step with this id, to change it.
    pub fn node_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    /// The steps right after this one.
    pub fn next(&self, id: &str) -> Vec<String> {
        let out = self.edges.iter().filter(|edge| !edge.back);
        out.filter(|edge| edge.from == id)
            .map(|edge| edge.to.clone())
            .collect()
    }

    /// The steps right before this one.
    pub fn prev(&self, id: &str) -> Vec<String> {
        let inward = self.edges.iter().filter(|edge| !edge.back);
        inward
            .filter(|edge| edge.to == id)
            .map(|edge| edge.from.clone())
            .collect()
    }

    /// Every step after this one.
    pub fn after(&self, id: &str) -> BTreeSet<String> {
        self.reach(id, Self::next)
    }

    /// Every step before this one.
    pub fn before(&self, id: &str) -> BTreeSet<String> {
        self.reach(id, Self::prev)
    }

    /// Everything found by going one way until nothing is left.
    fn reach(&self, id: &str, way: impl Fn(&Self, &str) -> Vec<String>) -> BTreeSet<String> {
        let (mut seen, mut todo) = (BTreeSet::new(), vec![id.to_owned()]);
        while let Some(id) = todo.pop() {
            todo.extend(
                way(self, &id)
                    .into_iter()
                    .filter(|one| seen.insert(one.clone())),
            );
        }
        seen
    }

    /// Who gets back what this step refuses.
    pub fn back_of(&self, id: &str) -> Option<&str> {
        self.backs_of(id).next()
    }

    /// The same, for a step that looks at several parts: one step for each of them.
    pub fn backs_of(&self, id: &str) -> impl Iterator<Item = &str> {
        let back = self.edges.iter().filter(move |edge| edge.back);
        back.filter(move |edge| edge.from == id)
            .map(|edge| edge.to.as_str())
    }

    /// Whether a step is done once for each part.
    pub fn repeats(&self) -> bool {
        self.steps().iter().any(|step| step.each)
    }

    /// The step done once that stands between two steps done for each part, when there is one: the parts could not follow
    /// each other through it.
    pub fn broken(&self) -> Option<&Node> {
        let each = |ids: BTreeSet<String>| {
            let mut found = ids.iter().filter_map(|id| self.node(id));
            found.any(|node| node.each)
        };
        let mut single = self.nodes.iter().filter(|node| !node.each);
        single.find(|node| each(self.before(&node.id)) && each(self.after(&node.id)))
    }

    /// Writes out the steps done for each part, once per part. What each part comes after is in the plan: its first steps
    /// wait for the last ones of those. Without parts, the work is one, and nothing changes.
    pub fn unroll(&self, parts: &[Task]) -> Self {
        if parts.is_empty() {
            return self.clone();
        }
        let each = |id: &str| self.node(id).is_some_and(|node| node.each);
        let named = |id: &str, part: &Task| format!("{id}.{}", part.id);
        let nodes = self.nodes.iter().flat_map(|node| {
            if node.each {
                parts.iter().map(|part| node.of_part(&part.id)).collect()
            } else {
                vec![node.clone()]
            }
        });
        let mut edges: Vec<Edge> = Vec::new();
        for edge in &self.edges {
            let (from, to) = (each(&edge.from), each(&edge.to));
            if !from && !to {
                edges.push(edge.clone());
                continue;
            }
            let own = |id: &str, each: bool, part| if each { named(id, part) } else { id.into() };
            edges.extend(parts.iter().map(|part| Edge {
                from: own(&edge.from, from, part),
                to: own(&edge.to, to, part),
                back: edge.back,
            }));
        }
        let runs: Vec<&Node> = self.steps().into_iter().filter(|step| step.each).collect();
        let alone = |ids: Vec<String>| !ids.iter().any(|id| each(id));
        for part in parts {
            for earlier in parts.iter().filter(|one| part.after.contains(&one.id)) {
                for last in runs.iter().filter(|step| alone(self.next(&step.id))) {
                    let first = runs.iter().filter(|step| alone(self.prev(&step.id)));
                    edges.extend(first.map(|first| Edge {
                        from: named(&last.id, earlier),
                        to: named(&first.id, part),
                        back: false,
                    }));
                }
            }
        }
        Self {
            nodes: nodes.collect(),
            edges,
        }
    }

    /// The steps that really run, in order: reached from the request, and on the way to the end.
    pub fn steps(&self) -> Vec<&Node> {
        let (from, to) = (self.after(START), self.before(END));
        let depths = self.depths();
        let mut steps: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|node| !node.who.is_empty() && from.contains(&node.id) && to.contains(&node.id))
            .collect();
        steps.sort_by_key(|node| (depths.get(&node.id), node.y));
        steps
    }

    /// How far each step is from the request, by the longest way.
    fn depths(&self) -> BTreeMap<String, usize> {
        let mut depths: BTreeMap<String, usize> =
            self.nodes.iter().map(|node| (node.id.clone(), 0)).collect();
        // No loop: after as many passes as there are steps, every way was followed to its end.
        for _ in &self.nodes {
            for edge in self.edges.iter().filter(|edge| !edge.back) {
                let far = depths.get(&edge.from).map_or(0, |depth| depth + 1);
                if let Some(depth) = depths.get_mut(&edge.to) {
                    *depth = far.max(*depth);
                }
            }
        }
        depths
    }

    /// Why a step never runs, "" when it does.
    pub fn loose(&self, id: &str) -> &'static str {
        if id == START || id == END || self.steps().iter().any(|step| step.id == id) {
            ""
        } else if self.prev(id).is_empty() {
            "Nobody hands it work"
        } else if self.next(id).is_empty() {
            "Hands it to nobody"
        } else {
            "Never reached"
        }
    }

    /// Whether a link may be drawn: forward it makes no loop, back it goes to an earlier step.
    pub fn fits(&self, from: &str, to: &str, back: bool) -> bool {
        let known = self.node(from).is_some() && self.node(to).is_some();
        if !known || from == to || to == START || from == END {
            return false;
        }
        let earlier = self.before(from).contains(to);
        if back {
            from != START && earlier
        } else {
            !earlier && !self.next(from).iter().any(|one| one == to)
        }
    }

    /// Links two steps, when it may be.
    pub fn link(&mut self, from: &str, to: &str) {
        if self.fits(from, to, false) {
            self.edges.push(Edge {
                from: from.into(),
                to: to.into(),
                back: false,
            });
        }
    }

    /// Tells where a step sends what it refuses, "" for nowhere.
    pub fn refuse(&mut self, from: &str, to: &str) {
        self.edges.retain(|edge| !(edge.back && edge.from == from));
        if self.fits(from, to, true) {
            self.edges.push(Edge {
                from: from.into(),
                to: to.into(),
                back: true,
            });
        }
    }

    /// Removes a link.
    pub fn cut(&mut self, gone: &Edge) {
        self.edges.retain(|edge| edge != gone);
        self.prune();
    }

    /// Drops the refusals that go to a step that is no longer before.
    fn prune(&mut self) {
        let kept = self.edges.iter();
        let kept = kept.filter(|edge| !edge.back || self.fits(&edge.from, &edge.to, true));
        self.edges = kept.cloned().collect();
    }

    /// Puts a step between others, and pushes what follows when there is no room.
    pub fn insert(&mut self, mut step: Node, from: &[String], to: &[String]) {
        let (id, (wide, tall)) = (step.id.clone(), step.size());
        let at =
            |ids: &[String]| -> Vec<&Node> { ids.iter().filter_map(|id| self.node(id)).collect() };
        let (left, right) = (at(from), at(to));
        let beside = match right.as_slice() {
            [one] if one.id != END => &right,
            _ if left.is_empty() => &right,
            _ => &left,
        };
        let count = i32::try_from(beside.len()).unwrap_or(1).max(1);
        step.y = beside.iter().map(|node| node.middle()).sum::<i32>() / count - tall / 2;
        let edge = left.iter().map(|node| node.right()).max();
        let first = right.iter().map(|node| node.x).min();
        step.x = edge.map_or(first.unwrap_or(0), |edge| edge + GAP);
        let lack = first.map_or(0, |first| step.x + wide + GAP - first);
        self.edges
            .retain(|edge| edge.back || !(from.contains(&edge.from) && to.contains(&edge.to)));
        self.nodes.push(step);
        from.iter().for_each(|one| self.link(one, &id));
        to.iter().for_each(|one| self.link(&id, one));
        if lack > 0 {
            let pushed = self.after(&id);
            let pushed = self
                .nodes
                .iter_mut()
                .filter(|node| pushed.contains(&node.id));
            pushed.for_each(|node| node.x += lack);
        }
    }

    /// Puts a step side by side with what already follows `from`: both do their part, then meet.
    pub fn branch(&mut self, step: Node, from: &str) {
        let beside = self.next(from).into_iter().next();
        let Some(beside) = beside.filter(|beside| beside != END) else {
            return self.insert(step, &[from.into()], &[END.into()]);
        };
        let id = step.id.clone();
        let meet = self.next(&beside).into_iter().next();
        self.nodes.push(step);
        self.link(from, &id);
        self.link(&id, meet.as_deref().unwrap_or(END));
    }

    /// Takes a step out, and links what was before it to what was after.
    pub fn remove(&mut self, id: &str) {
        if id == START || id == END {
            return;
        }
        let (from, to) = (self.prev(id), self.next(id));
        self.nodes.retain(|node| node.id != id);
        self.edges.retain(|edge| edge.from != id && edge.to != id);
        for a in &from {
            for b in &to {
                if !self.after(a).contains(b) {
                    self.link(a, b);
                }
            }
        }
        self.prune();
    }

    /// Lines everything up: one column per moment, what is linked to nothing underneath.
    pub fn tidy(&mut self) {
        let depths = self.depths();
        let run: Vec<String> = self.steps().iter().map(|step| step.id.clone()).collect();
        let mut columns: BTreeMap<usize, Vec<&str>> = BTreeMap::from([(0, vec![START])]);
        for id in &run {
            let depth = depths.get(id).copied().unwrap_or(1);
            columns.entry(depth).or_default().push(id);
        }
        columns.insert(usize::MAX, vec![END]);
        let (mut places, mut x, mut floor) = (BTreeMap::new(), 0, 0);
        for column in columns.values() {
            let sizes = column.iter().filter_map(|id| self.node(id)).map(Node::size);
            let (wide, tall) = sizes.fold((0, -ROW), |(wide, tall), size| {
                (wide.max(size.0), tall + size.1 + ROW)
            });
            let mut y = -tall / 2;
            for id in column {
                places.insert((*id).to_owned(), (x, y));
                y += self.node(id).map_or(0, |node| node.size().1) + ROW;
            }
            floor = floor.max(y);
            x += wide + GAP;
        }
        let mut aside = 0;
        for node in &mut self.nodes {
            (node.x, node.y) = places.get(&node.id).copied().unwrap_or_else(|| {
                aside += 1;
                ((aside - 1) * (node.size().0 + GAP), floor + ROW)
            });
        }
    }

    /// An id no step has.
    pub fn free_id(&self) -> String {
        let taken = |id: &String| self.node(id).is_some();
        let mut ids = (1..).map(|number| format!("s{number}"));
        ids.find(|id| !taken(id)).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// design, check (refuses to design), code, review (refuses to code).
    fn graph() -> Graph {
        let step = |id: &str| Node::step(id, &format!("who-{id}"), "");
        Graph::line(&[
            (step("design"), ""),
            (step("check"), "design"),
            (step("code"), ""),
            (step("review"), "code"),
        ])
    }

    fn order(graph: &Graph) -> Vec<&str> {
        graph.steps().iter().map(|step| step.id.as_str()).collect()
    }

    #[test]
    fn a_line_runs_in_order_and_knows_who_gets_a_refusal() {
        let graph = graph();
        assert_eq!(order(&graph), ["design", "check", "code", "review"]);
        assert_eq!(graph.back_of("review"), Some("code"));
        assert_eq!(graph.back_of("code"), None);
        assert_eq!(graph.next(START), ["design"]);
        assert_eq!(graph.prev(END), ["review"]);
        assert!(order(&Graph::default()).is_empty());
    }

    #[test]
    fn a_link_never_makes_a_loop_and_a_refusal_only_goes_back() {
        let graph = graph();
        for (from, to, back, fits) in [
            ("design", "code", false, true),
            ("code", "design", false, false),
            ("design", "check", false, false),
            ("code", "code", false, false),
            ("code", START, false, false),
            (END, "code", false, false),
            ("code", "design", true, true),
            ("design", "code", true, false),
            (START, "code", true, false),
            ("code", "nope", false, false),
        ] {
            assert_eq!(graph.fits(from, to, back), fits, "{from} {to} {back}");
        }
    }

    #[test]
    fn a_step_can_be_put_between_beside_and_taken_out() {
        let mut graph = graph();
        let step = |id: &str| Node::step(id, "x", "");
        graph.insert(step("test"), &["code".into()], &["review".into()]);
        assert_eq!(order(&graph), ["design", "check", "code", "test", "review"]);
        assert_eq!(graph.back_of("review"), Some("code"));
        graph.branch(step("docs"), "code");
        graph.tidy();
        assert_eq!(graph.next("docs"), ["review"]);
        assert_eq!(graph.node("docs").unwrap().x, graph.node("test").unwrap().x);
        graph.remove("code");
        assert_eq!(graph.next("check"), ["test", "docs"]);
        assert_eq!(graph.back_of("review"), None, "nobody is left to get it");
        graph.remove(START);
        assert!(graph.node(START).is_some());
        graph.branch(step("last"), "review");
        assert_eq!(graph.prev(END), ["last"]);
    }

    #[test]
    fn a_step_that_never_runs_says_why() {
        let mut graph = graph();
        graph.nodes.push(Node::step("alone", "x", ""));
        assert_eq!(graph.loose("alone"), "Nobody hands it work");
        graph.link("code", "alone");
        assert_eq!(graph.loose("alone"), "Hands it to nobody");
        assert_eq!((graph.loose("code"), graph.loose(END)), ("", ""));
        graph.cut(&Edge {
            from: "design".into(),
            to: "check".into(),
            back: false,
        });
        assert_eq!(graph.loose("design"), "Hands it to nobody");
        assert_eq!(graph.loose("check"), "Nobody hands it work");
        assert_eq!(graph.loose("code"), "Never reached");
        assert_eq!(graph.back_of("check"), None);
        assert_eq!(graph.free_id(), "s1");
    }

    /// A reference, then for each part a drawing and its check, then a look at the whole.
    fn repeated() -> Graph {
        let step = |id: &str, each| Node {
            each,
            ..Node::step(id, "x", "")
        };
        Graph::line(&[
            (step("ref", false), ""),
            (step("draw", true), ""),
            (step("check", true), "draw"),
            (step("whole", false), "draw"),
        ])
    }

    fn part(id: &str, after: &[&str]) -> Task {
        Task {
            id: id.into(),
            after: after.iter().map(|id| (*id).into()).collect(),
            ..Task::default()
        }
    }

    #[test]
    fn a_step_for_each_part_is_written_out_once_per_part() {
        let drawn = repeated();
        assert!(drawn.repeats() && !graph().repeats());
        assert_eq!(drawn.unroll(&[]), drawn);
        let alone = drawn.unroll(&[part("a", &[]), part("b", &[])]);
        assert_eq!(alone.next("ref"), ["draw.a", "draw.b"]);
        assert_eq!(alone.next("draw.a"), ["check.a"]);
        assert_eq!(alone.prev("whole"), ["check.a", "check.b"]);
        assert_eq!(alone.back_of("check.b"), Some("draw.b"));
        let backs: Vec<&str> = alone.backs_of("whole").collect();
        assert_eq!(backs, ["draw.a", "draw.b"]);
        assert!(!alone.after("draw.a").contains("check.b"));
        let node = alone.node("draw.b").unwrap();
        assert_eq!((node.part.as_str(), node.drawn()), ("b", "draw"));
        assert_eq!(alone.node("ref").unwrap().drawn(), "ref");
        let chained = drawn.unroll(&[part("a", &[]), part("b", &["a"])]);
        assert_eq!(chained.prev("draw.b"), ["ref", "check.a"]);
        let order: Vec<&str> = order(&chained);
        assert_eq!(
            order,
            ["ref", "draw.a", "check.a", "draw.b", "check.b", "whole"]
        );
    }

    #[test]
    fn a_step_done_once_cannot_stand_between_two_done_for_each_part() {
        let mut graph = repeated();
        assert_eq!(graph.broken(), None);
        let once = Node::step("once", "x", "");
        graph.insert(once, &["draw".into()], &["check".into()]);
        assert_eq!(graph.broken().map(|node| node.id.as_str()), Some("once"));
        graph.node_mut("once").unwrap().each = true;
        assert_eq!(graph.broken(), None);
    }

    #[test]
    fn nothing_overlaps_once_tidy() {
        let mut graph = graph();
        graph.branch(Node::step("beside", "x", ""), "check");
        graph.nodes.push(Node::step("alone", "x", ""));
        graph.tidy();
        for (at, a) in graph.nodes.iter().enumerate() {
            for b in &graph.nodes[at + 1..] {
                let apart = a.right() <= b.x
                    || b.right() <= a.x
                    || a.y + a.size().1 <= b.y
                    || b.y + b.size().1 <= a.y;
                assert!(apart, "{} is on {}", a.id, b.id);
            }
        }
    }
}

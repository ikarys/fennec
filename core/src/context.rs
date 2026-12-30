//! What fills the memory of the model in a conversation, part by part, before it is put in words.

/// How much a model holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    /// All it holds, in tokens.
    pub holds: u64,
    /// From this many on, the conversation is summed up.
    pub tight: u64,
}

/// What a part is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// What the tools gave back.
    Results,
    /// What the model thought.
    Thoughts,
    /// What it said.
    Answers,
    /// What it asked its tools.
    Calls,
    /// The rules and the tools, sent each time.
    Standing,
    /// The pictures it looked at.
    Pictures,
    /// What the user said.
    Messages,
    /// The summary of what came before.
    Summary,
}

/// One part of what the model holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// What it is made of.
    pub kind: Kind,
    /// How much it weighs, against the other parts: about its tokens.
    pub weight: u64,
    /// How many things there are in it.
    pub count: usize,
    /// What it is made of in turn, when that says more.
    pub pieces: Vec<Piece>,
}

/// One piece of a part: a tool, the rules…
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// Its name.
    pub name: String,
    /// How much it weighs, as for the part.
    pub weight: u64,
    /// How many times it is there.
    pub count: usize,
}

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

/// Tells what the user kept from earlier sessions from the rules it is sent with. `weight` is about its tokens.
pub fn set_apart(parts: &mut [Part], weight: u64) {
    let standing = parts.iter_mut().find(|part| part.kind == Kind::Standing);
    let Some(pieces) = standing.map(|part| &mut part.pieces) else {
        return;
    };
    if let Some(rules) = pieces.iter_mut().find(|piece| piece.name == "rules") {
        let weight = weight.min(rules.weight);
        rules.weight -= weight;
        pieces.push(Piece {
            name: "memory".into(),
            weight,
            count: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_is_taken_out_of_the_rules() {
        let piece = |name: &str, weight| Piece {
            name: name.into(),
            weight,
            count: 0,
        };
        let mut parts = [Part {
            kind: Kind::Standing,
            weight: 90,
            count: 0,
            pieces: vec![piece("rules", 60), piece("tools", 30)],
        }];
        set_apart(&mut parts, 20);
        let apart = [piece("rules", 40), piece("tools", 30), piece("memory", 20)];
        assert_eq!(parts[0].pieces, apart);
        set_apart(&mut [], 20);
    }
}

//! The mark of a project: a picture and a colour, to know it at a glance.

use serde::Serialize;

use crate::view::entry::NO_FOLDER;

/// Pictures a project can have. A change to this list changes the marks people are used to.
const SIGNS: [&str; 32] = [
    "cactus",
    "two-hump-camel",
    "amphora",
    "compass",
    "tent",
    "crescent-moon",
    "scorpion",
    "honey-pot",
    "kite",
    "potted-plant",
    "honeybee",
    "octopus",
    "parrot",
    "lemon",
    "watermelon",
    "kiwi-fruit",
    "hot-pepper",
    "game-die",
    "puzzle-piece",
    "guitar",
    "ringed-planet",
    "sailboat",
    "balloon",
    "bell",
    "thread",
    "turtle",
    "lizard",
    "coconut",
    "palm-tree",
    "hibiscus",
    "snail",
    "mushroom",
];

/// What tells a project from its neighbours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Mark {
    /// A drawing of `web/src/ui/signs.svg`.
    pub sign: &'static str,
    /// Its colour.
    pub hue: Hue,
}

/// The colours of the projects. None of them says a state: orange waits for the user, green went well, red did not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hue {
    /// Blue and green.
    Teal,
    /// Light red.
    Pink,
    /// Blue and red.
    Violet,
    /// The one of the agent.
    Blue,
}

impl Mark {
    /// The mark of the project with this key: always the same one, whatever the other projects are.
    pub fn of(key: &str) -> Self {
        if key == NO_FOLDER {
            return Self {
                sign: "speech-balloon",
                hue: Hue::Violet,
            };
        }
        // FNV-1a: the hasher of the standard library may change with its version.
        let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        let [.., high, low] = (hash ^ (hash >> 32)).to_be_bytes();
        let hues = [Hue::Teal, Hue::Pink, Hue::Violet, Hue::Blue];
        Self {
            sign: SIGNS[usize::from(low) % SIGNS.len()],
            hue: hues[usize::from(high) % hues.len()],
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn a_project_keeps_its_mark_and_two_projects_seldom_share_it() {
        assert_eq!(Mark::of("/home/me/shop"), Mark::of("/home/me/shop"));
        assert_eq!(Mark::of(NO_FOLDER).sign, "speech-balloon");
        let seen: HashSet<String> = (0..40)
            .map(|at| format!("{:?}", Mark::of(&format!("/home/me/project-{at}"))))
            .collect();
        assert!(seen.len() > 25, "{} marks for 40 projects", seen.len());
    }

    #[test]
    fn every_picture_is_drawn() {
        let drawn = include_str!("../../../web/src/ui/signs.svg");
        for sign in SIGNS.iter().chain(&[Mark::of(NO_FOLDER).sign]) {
            assert!(drawn.contains(&format!("id=\"{sign}\"")), "{sign}");
        }
    }

    #[test]
    fn a_mark_does_not_change_with_a_new_version() {
        let json = serde_json::to_value(Mark::of("/home/me/shop")).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "sign": "kiwi-fruit", "hue": "pink" })
        );
    }
}

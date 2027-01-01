//! The screens of a mock-up side by side: the size of each one, and its place.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::handed::FOLDER;

/// Where the mock-ups are kept, each in its own folder, beside the other files that are only shown.
const MOCKUPS: &str = "mockups";
/// The size of a screen that does not say its own.
const DESKTOP: (u32, u32) = (1280, 800);
/// The smallest and the largest side of a screen: what a page says of itself is not trusted.
const SIDES: (u32, u32) = (200, 4000);
/// Room between two screens of a line, and between two lines: their names stand there.
const GAP: (u32, u32) = (120, 220);
/// Room for the name of a row, above its screens.
const NAMED: u32 = 140;
/// A line goes on below past this width: four screens of a computer.
const WIDEST: u32 = 5600;

/// A screen that was written, before it has a place.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    /// Its path in the folder.
    pub path: String,
    /// Its own address.
    pub url: String,
    /// Last change of what it is made of, in Unix seconds.
    pub at: f64,
    /// Its width and its height.
    pub size: (u32, u32),
}

/// A screen at its place.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Screen {
    /// Its path in the folder.
    pub path: String,
    /// Its name for the user.
    pub name: String,
    /// Its own address.
    pub url: String,
    /// Last change of what it is made of, in Unix seconds.
    pub at: f64,
    /// Where it is, from the left.
    pub x: u32,
    /// Where it is, from the top.
    pub y: u32,
    /// Its width.
    pub wide: u32,
    /// Its height.
    pub tall: u32,
}

/// Screens that go together, a flow or a version, under one name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    /// Its name for the user.
    pub name: String,
    /// Where its screens start, from the top: its name is above theirs.
    pub y: u32,
}

/// A mock-up.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Board {
    /// Its name for the user.
    pub name: String,
    /// The rows that have a name.
    pub rows: Vec<Row>,
    /// Its screens, in the order they are read.
    pub screens: Vec<Screen>,
}

impl Board {
    /// Lays out the screens of the mock-up kept in `folder`: one row for each folder in it, each in the order of the
    /// names of its files.
    pub fn of(folder: &str, drawn: Vec<Drawn>) -> Self {
        let mut groups: BTreeMap<String, Vec<Drawn>> = BTreeMap::new();
        for one in drawn {
            let own = one.path.strip_prefix(folder).unwrap_or(&one.path);
            let row = own.rsplit_once('/').map_or("", |(row, _)| row);
            let row = row.trim_start_matches('/').to_owned();
            groups.entry(row).or_default().push(one);
        }
        let (mut rows, mut screens, mut y) = (Vec::new(), Vec::new(), 0);
        for (row, mut group) in groups {
            if !row.is_empty() {
                y += NAMED;
                rows.push(Row {
                    name: name_of(&row),
                    y,
                });
            }
            group.sort_by(|a, b| a.path.cmp(&b.path));
            let (mut x, mut tallest) = (0, 0);
            for one in group {
                let (wide, tall) = one.size;
                if x > 0 && x + wide > WIDEST {
                    (x, y, tallest) = (0, y + tallest + GAP.1, 0);
                }
                let file = one.path.rsplit('/').next().unwrap_or_default();
                screens.push(Screen {
                    name: name_of(file.rsplit_once('.').map_or(file, |(stem, _)| stem)),
                    path: one.path,
                    url: one.url,
                    at: one.at,
                    x,
                    y,
                    wide,
                    tall,
                });
                x += wide + GAP.0;
                tallest = tallest.max(tall);
            }
            y += tallest + GAP.1;
        }
        let name = folder.rsplit('/').next().unwrap_or_default();
        Self {
            name: name_of(name),
            rows,
            screens,
        }
    }
}

/// The folder of the mock-up a file is part of, `None` for any other file.
pub fn folder_of(path: &str) -> Option<&str> {
    let inside = path.strip_prefix(FOLDER)?.strip_prefix('/')?;
    let (name, _) = inside
        .strip_prefix(MOCKUPS)?
        .strip_prefix('/')?
        .split_once('/')?;
    let end = path.len() - inside.len() + MOCKUPS.len() + 1 + name.len();
    (!name.is_empty()).then(|| &path[..end])
}

/// The size a page says it is drawn for, in its `<meta name="viewport" content="width=390, height=844">`.
pub fn size_of(page: &str) -> (u32, u32) {
    let page = page.to_ascii_lowercase();
    let tags = page.split("<meta").skip(1);
    let said = tags
        .filter_map(|rest| rest.split('>').next())
        .find(|tag| tag.contains("viewport"))
        .unwrap_or_default();
    let side = |name: &str, usual: u32| {
        // `min-width` or `device-width` are not the width.
        let mut parts = said.split([',', ';', '"', '\'']);
        let value = parts.find_map(|part| {
            let (key, value) = part.split_once('=')?;
            (key.trim() == name).then(|| value.trim().trim_end_matches("px").parse::<u32>().ok())?
        });
        value.map_or(usual, |value| value.clamp(SIDES.0, SIDES.1))
    };
    (side("width", DESKTOP.0), side("height", DESKTOP.1))
}

/// The name of a file or a folder as words. The number that gives its order is left out.
fn name_of(file: &str) -> String {
    let words = file.trim_start_matches(|c: char| c.is_ascii_digit());
    let order = file.len() - words.len();
    let rest = words.trim_start_matches(['-', '_', '.', ' ']);
    // Three digits are a name: 404.
    let is_order = (1..=2).contains(&order) && !rest.is_empty() && rest.len() < words.len();
    let said = if is_order { rest } else { file };
    let said = said.replace(['-', '_'], " ");
    let mut letters = said.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOP: &str = ".fennec/mockups/shop";

    fn drawn(path: &str, size: (u32, u32)) -> Drawn {
        Drawn {
            path: format!("{SHOP}/{path}"),
            url: String::new(),
            at: 1.0,
            size,
        }
    }

    #[test]
    fn only_a_file_in_the_folder_of_a_mock_up_is_part_of_one() {
        assert_eq!(folder_of(".fennec/mockups/shop/01-home.html"), Some(SHOP));
        assert_eq!(folder_of(".fennec/mockups/shop/a/home.html"), Some(SHOP));
        for path in [
            ".fennec/mockups/home.html",
            ".fennec/mockups//home.html",
            ".fennec/mockupsx/shop/home.html",
            ".fennec/fox.png",
            "site/.fennec/mockups/shop/home.html",
            "index.html",
        ] {
            assert_eq!(folder_of(path), None, "{path}");
        }
    }

    #[test]
    fn a_page_says_its_size_and_is_not_believed_when_it_is_absurd() {
        let meta = |content: &str| size_of(&format!("<head><META name='viewport' {content}>"));
        assert_eq!(meta(r#"content="width=390, height=844""#), (390, 844));
        assert_eq!(meta("content='height=900px;width=768px'"), (768, 900));
        assert_eq!(
            size_of(r#"<meta content="width=390" name="viewport">"#).0,
            390
        );
        for usual in [
            r#"content="width=device-width, initial-scale=1""#,
            r#"content="min-width=3, width=-4, height=""#,
            "",
        ] {
            assert_eq!(meta(usual), DESKTOP, "{usual}");
        }
        assert_eq!(meta(r#"content="width=1, height=4000000000""#), SIDES);
        assert_eq!(size_of("<p>width=390</p><meta"), DESKTOP);
    }

    #[test]
    fn screens_follow_the_order_of_their_files_and_each_folder_is_a_row() {
        let phone = (390, 844);
        let board = Board::of(
            SHOP,
            vec![
                drawn("dark/home.html", phone),
                drawn("02-basket_full.html", phone),
                drawn("01-home.html", phone),
            ],
        );
        assert_eq!(board.name, "Shop");
        let seen: Vec<_> = board
            .screens
            .iter()
            .map(|one| (one.name.as_str(), one.x, one.y))
            .collect();
        let below = 844 + GAP.1 + NAMED;
        assert_eq!(
            seen,
            [
                ("Home", 0, 0),
                ("Basket full", 390 + GAP.0, 0),
                ("Home", 0, below)
            ]
        );
        let row = Row {
            name: "Dark".into(),
            y: below,
        };
        assert_eq!(board.rows, [row]);
    }

    #[test]
    fn a_long_row_goes_on_below_the_tallest_of_its_line() {
        let mut screens: Vec<_> = (1..=5)
            .map(|at| drawn(&format!("{at}-a.html"), DESKTOP))
            .collect();
        screens[1].size.1 = 2000;
        let board = Board::of(SHOP, screens);
        let last = &board.screens[4];
        assert_eq!((last.x, last.y), (0, 2000 + GAP.1));
        assert_eq!(board.screens[3].y, 0);
    }

    #[test]
    fn a_number_is_an_order_only_before_a_name() {
        for (file, name) in [
            ("01-sign-in", "Sign in"),
            ("404", "404"),
            ("404-lost", "404 lost"),
            ("7", "7"),
            ("3d", "3d"),
            ("été", "Été"),
        ] {
            assert_eq!(name_of(file), name);
        }
    }
}

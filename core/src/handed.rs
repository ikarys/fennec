//! The files the user hands with a message. Its text names them at its end, where the agent reads them; the page shows
//! them apart from the words.

use serde::Serialize;

/// Where these files are kept in the copy of the agent.
pub const FOLDER: &str = ".fennec";
/// Endings of the files a page shows as pictures.
const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "svg"];

/// How a file is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Itself.
    Picture,
    /// By its name.
    File,
}

/// A file handed with a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Handed {
    /// Where it is kept.
    pub path: String,
    /// Its name.
    pub name: String,
    /// How it is shown.
    pub kind: Kind,
}

impl Handed {
    /// The file kept at this path, `None` when no file handed over can be there.
    pub fn at(path: &str) -> Option<Self> {
        let name = path.strip_prefix(FOLDER)?.strip_prefix('/')?;
        let odd = |c: char| c == '/' || c.is_whitespace();
        if name.is_empty() || name.starts_with('.') || name.contains(odd) {
            return None;
        }
        Some(Self {
            path: path.into(),
            name: name.into(),
            kind: if is_picture(name) {
                Kind::Picture
            } else {
                Kind::File
            },
        })
    }
}

/// Whether a page shows this file as a picture.
pub fn is_picture(path: &str) -> bool {
    let ending = path.rsplit_once('.').map_or("", |(_, ending)| ending);
    PICTURES.iter().any(|one| ending.eq_ignore_ascii_case(one))
}

/// The words of a message, and the files it names at its end. A path inside a sentence stays there.
pub fn split(text: &str) -> (&str, Vec<Handed>) {
    let (mut words, mut files) = (text, Vec::new());
    loop {
        let read = words.trim_end();
        let last = read.rsplit(char::is_whitespace).next().unwrap_or_default();
        let Some(file) = Handed::at(last) else { break };
        files.push(file);
        words = &read[..read.len() - last.len()];
    }
    files.reverse();
    let words = if files.is_empty() {
        text
    } else {
        words.trim_end()
    };
    (words, files)
}

/// The text of a message, from its words and the paths of its files.
pub fn join<S: AsRef<str>>(words: &str, paths: &[S]) -> String {
    if paths.is_empty() {
        return words.to_owned();
    }
    let paths: Vec<&str> = paths.iter().map(AsRef::as_ref).collect();
    let paths = paths.join(" ");
    match words.trim_end() {
        "" => paths,
        words => format!("{words}\n\n{paths}"),
    }
}

/// What a message is about: what it says, without the marks of Markdown, else the name of its first file.
pub fn title(text: &str) -> String {
    let (words, files) = split(text);
    match files.into_iter().next() {
        Some(file) if words.trim().is_empty() => file.name,
        _ => words.replace(['`', '*'], ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_keeps_words_and_files() {
        let text = join("Look at this", &[".fennec/a.png", ".fennec/b.md"]);
        assert_eq!(text, "Look at this\n\n.fennec/a.png .fennec/b.md");
        let (words, files) = split(&text);
        assert_eq!(words, "Look at this");
        assert_eq!(
            files,
            vec![
                Handed {
                    path: ".fennec/a.png".into(),
                    name: "a.png".into(),
                    kind: Kind::Picture,
                },
                Handed {
                    path: ".fennec/b.md".into(),
                    name: "b.md".into(),
                    kind: Kind::File,
                },
            ]
        );
        let (words, files) = split("Look at .fennec/a.png .fennec/b.md ");
        assert_eq!(words, "Look at");
        assert_eq!(files.len(), 2);
        let no_paths: Vec<&str> = Vec::new();
        assert_eq!(join("hello  ", &no_paths), "hello  ");
    }

    #[test]
    fn path_in_the_middle_stays_in_the_words() {
        let (words, files) = split("See .fennec/a.png now");
        assert_eq!(words, "See .fennec/a.png now");
        assert!(files.is_empty());
        let (words, files) = split("See .fennec/a.png now .fennec/b.md");
        assert_eq!(words, "See .fennec/a.png now");
        assert_eq!(
            files,
            vec![Handed {
                path: ".fennec/b.md".into(),
                name: "b.md".into(),
                kind: Kind::File,
            }]
        );
    }

    #[test]
    fn files_alone_have_no_words() {
        let (words, files) = split(".fennec/a.png .fennec/b.md");
        assert_eq!(words, "");
        assert_eq!(
            files,
            vec![
                Handed {
                    path: ".fennec/a.png".into(),
                    name: "a.png".into(),
                    kind: Kind::Picture,
                },
                Handed {
                    path: ".fennec/b.md".into(),
                    name: "b.md".into(),
                    kind: Kind::File,
                },
            ]
        );
        assert_eq!(join("", &[".fennec/a.png"]), ".fennec/a.png");
        assert_eq!(join("   ", &[".fennec/a.png"]), ".fennec/a.png");
    }

    #[test]
    fn several_lines_of_words_are_kept_as_they_are() {
        let words = "First line.\nSecond line.\n\nThird line.";
        let text = join(words, &[".fennec/a.png"]);
        assert_eq!(
            text,
            "First line.\nSecond line.\n\nThird line.\n\n.fennec/a.png"
        );
        let (split_words, files) = split(&text);
        assert_eq!(split_words, words);
        assert_eq!(files.len(), 1);
        let (unchanged, files) = split(words);
        assert_eq!(unchanged, words);
        assert!(files.is_empty());
    }

    #[test]
    fn invalid_paths_are_not_files() {
        assert_eq!(Handed::at(".fennec/versions/a.png"), None);
        assert_eq!(Handed::at(".fennec/"), None);
        assert_eq!(Handed::at("x/.fennec/a.png"), None);
        assert_eq!(Handed::at(".fennec/.hidden.png"), None);
        assert_eq!(Handed::at(".fennec/a b.png"), None);
        let (words, files) = split("Look at .fennec/versions/a.png");
        assert_eq!(words, "Look at .fennec/versions/a.png");
        assert!(files.is_empty());
    }

    #[test]
    fn kinds_follow_the_extension_and_title_uses_words_or_the_first_file() {
        assert_eq!(
            Handed::at(".fennec/A.PNG"),
            Some(Handed {
                path: ".fennec/A.PNG".into(),
                name: "A.PNG".into(),
                kind: Kind::Picture,
            })
        );
        assert_eq!(
            Handed::at(".fennec/notes.md"),
            Some(Handed {
                path: ".fennec/notes.md".into(),
                name: "notes.md".into(),
                kind: Kind::File,
            })
        );
        assert_eq!(
            Handed::at(".fennec/png"),
            Some(Handed {
                path: ".fennec/png".into(),
                name: "png".into(),
                kind: Kind::File,
            })
        );
        assert_eq!(title("Look at .fennec/a.png"), "Look at");
        assert_eq!(title(".fennec/a.png .fennec/b.md"), "a.png");
        assert_eq!(title("hello"), "hello");
        assert_eq!(title(""), "");
    }
}

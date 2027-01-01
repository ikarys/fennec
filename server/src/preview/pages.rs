//! The files of a conversation worth showing, and where to read them.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use fennec_core::changes::{Passage, passages};
use fennec_core::conversation::{Conversation, Role};
use fennec_core::view::board::{Board, Drawn, folder_of, size_of};
use serde::Serialize;

use crate::error::{ApiError, Result};
use crate::workspace::copies::Copies;
use crate::workspace::names::{PICTURES, skipped};
use crate::workspace::tree;

/// What the agent writes to start an app that needs a server of its own.
pub const APP: &str = "preview.sh";
/// Files a web page is made of: one that changes means that the page did.
const PARTS: [&str; 13] = [
    "html", "htm", "css", "js", "mjs", "json", "svg", "png", "jpg", "jpeg", "gif", "webp", "md",
];

/// How a file is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The app itself.
    App,
    /// The screens of a mock-up, side by side.
    Board,
    /// A web page.
    Page,
    /// Markdown.
    Text,
    /// A picture.
    Picture,
}

/// Something to show.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Page {
    /// Its path in the folder.
    pub path: String,
    /// How to show it.
    pub kind: Kind,
    /// Its last change, in Unix seconds.
    pub at: f64,
    /// Its own address, "" for a text or a mock-up: the client shows it itself.
    pub url: String,
    /// What deleting it does, "" for the app: it is more than a file.
    pub loss: &'static str,
    /// The screens of a mock-up, `None` for the rest.
    pub board: Option<Board>,
}

/// The time of a file comes from a clock that moves by steps: it can be a little behind, in seconds.
const CLOCK_STEP: f64 = 0.02;
/// A page says its size in its first bytes: no more of it is read.
const HEAD: u64 = 4096;

/// Everything to show, what answers the last request on top.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Pages {
    /// The files.
    pub pages: Vec<Page>,
    /// Address of the files, ended by `/`: pictures of the conversation are read there.
    pub files_url: String,
    /// Last change of anything they are made of, in Unix seconds.
    pub pages_at: f64,
}

/// Lists what was made since the conversation began: the app, the web pages, the texts and the pictures, those shown in
/// the talk too.
// ponytail: walks the copy at every read; keep the list in the state if big folders make it slow
pub fn made(c: &Conversation, copies: &Copies, port: u16) -> Pages {
    let (work, base) = (copies.work(), copies.base());
    let fresh: Vec<(String, f64)> = listed(&work)
        .filter_map(|(path, file)| Some((path, modified(&file)?)))
        .filter(|(_, at)| *at + CLOCK_STEP >= c.created)
        .collect();
    let app = work.join(APP).is_file();
    // Anything can change what an app shows, less so what the others do.
    let pages_at = fresh
        .iter()
        .filter(|(path, _)| app || is_part(path))
        .map(|(_, at)| *at)
        .fold(0.0, f64::max);
    let host = c.id.trim_start_matches("c_");
    let files_url = format!("http://{host}.localhost:{port}/");
    let (drawn, fresh): (Vec<_>, Vec<_>) = fresh
        .into_iter()
        .partition(|(path, _)| folder_of(path).is_some());
    let alone = fresh.into_iter().filter_map(|(path, at)| {
        let kind = kind_of(&path)?;
        let url = if kind == Kind::Text {
            String::new()
        } else {
            format!("{files_url}{}", encoded(&path))
        };
        let loss = if tree::exists(&base.join(&path)) {
            "It goes from the copy of the agent. The one in your folder goes once you accept it."
        } else if path.starts_with(PICTURES) {
            "It goes from this session, and from its chat. Nothing changes in your folder."
        } else {
            "It goes from the copy of the agent. Nothing changes in your folder."
        };
        Some(Page {
            path,
            kind,
            at,
            url,
            loss,
            board: None,
        })
    });
    let mut pages: Vec<Page> = alone.chain(boards(drawn, &work, &files_url)).collect();
    let asked = c
        .messages
        .iter()
        .filter(|message| message.role == Role::User)
        .map(|m| m.at)
        .fold(0.0, f64::max);
    // What answers the last request comes first, then the index, then what is the least deep.
    pages.sort_by_cached_key(|page| {
        let index = Path::new(&page.path)
            .file_stem()
            .is_some_and(|stem| stem.eq_ignore_ascii_case("index"));
        (
            Reverse(page.at + CLOCK_STEP >= asked),
            page.kind,
            Reverse(index),
            page.path.matches('/').count(),
            page.path.clone(),
        )
    });
    let first = app.then(|| Page {
        path: APP.into(),
        kind: Kind::App,
        at: pages_at,
        url: format!("http://app-{host}.localhost:{port}/"),
        loss: "",
        board: None,
    });
    Pages {
        pages: first.into_iter().chain(pages).collect(),
        files_url,
        pages_at,
    }
}

/// The mock-ups these files make, with the time of each file. A folder without a screen is not one yet.
fn boards(files: Vec<(String, f64)>, work: &Path, files_url: &str) -> Vec<Page> {
    let mut folders: BTreeMap<String, Vec<(String, f64)>> = BTreeMap::new();
    for (path, at) in files {
        if let Some(folder) = folder_of(&path) {
            folders
                .entry(folder.to_owned())
                .or_default()
                .push((path, at));
        }
    }
    let boards = folders.into_iter().filter_map(|(folder, files)| {
        let is_screen = |path: &str| kind_of(path) == Some(Kind::Page);
        let latest = |at: f64, (_, other): &(String, f64)| at.max(*other);
        // A style or a picture can change any of its screens.
        let shared = files
            .iter()
            .filter(|(path, _)| !is_screen(path))
            .fold(0.0, latest);
        let drawn: Vec<Drawn> = files
            .iter()
            .filter(|(path, _)| is_screen(path))
            .filter_map(|(path, at)| {
                Some(Drawn {
                    size: size_of(&head(work, path)?),
                    url: format!("{files_url}{}", encoded(path)),
                    path: path.clone(),
                    at: at.max(shared),
                })
            })
            .collect();
        (!drawn.is_empty()).then(|| Page {
            board: Some(Board::of(&folder, drawn)),
            path: folder,
            kind: Kind::Board,
            at: files.iter().fold(0.0, latest),
            url: String::new(),
            loss: "All its screens go from this session. Nothing changes in your folder.",
        })
    });
    boards.collect()
}

/// The start of a page, `None` when it cannot be served: a link can lead out of the copy.
fn head(work: &Path, path: &str) -> Option<String> {
    let mut start = Vec::new();
    let file = fs::File::open(find(work, path).ok()?).ok()?;
    file.take(HEAD).read_to_end(&mut start).ok()?;
    Some(String::from_utf8_lossy(&start).into_owned())
}

/// Every file of the agent's copy, with the pictures of the talk and the mock-ups. No link is followed on the way to one.
fn listed(work: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    let shown = tree::files(&work.join(PICTURES))
        .into_iter()
        .map(|(path, file)| (format!("{PICTURES}/{path}"), file))
        .filter(|(path, _)| kind_of(path) == Some(Kind::Picture) || folder_of(path).is_some());
    tree::files(work).into_iter().chain(shown)
}

/// Deletes one of the files to show from the agent's copy, or a whole mock-up. The path comes from the page: only one
/// that is listed is taken, so that nothing outside of the copy can be named.
pub fn delete(work: &Path, path: &str) -> Result<()> {
    if listed(work).any(|(own, _)| folder_of(&own) == Some(path)) {
        let folder = work.join(path);
        // The agent could have put a link on the way, to a folder of the user.
        if folder.canonicalize()? != work.canonicalize()?.join(path) {
            return Err(ApiError::missing("This mock-up is not in the preview"));
        }
        return Ok(fs::remove_dir_all(folder)?);
    }
    let found = listed(work).find(|(own, _)| own == path && kind_of(own).is_some());
    let (_, file) = found.ok_or_else(|| ApiError::missing("This file is not in the preview"))?;
    Ok(fs::remove_file(file)?)
}

/// The file of the agent's copy an address points to. Nothing outside of it, nothing secret.
pub fn find(work: &Path, path: &str) -> Result<PathBuf> {
    let file = || {
        let root = work.canonicalize().ok()?;
        let mut found = root
            .join(path.trim_start_matches('/'))
            .canonicalize()
            .ok()?;
        if found.is_dir() {
            found = found.join("index.html").canonicalize().ok()?;
        }
        let inside = found.strip_prefix(&root).ok()?;
        let hidden = inside
            .iter()
            .any(|part| part == ".git" || skipped(&part.to_string_lossy()));
        (found.is_file() && !hidden).then_some(found)
    };
    file().ok_or_else(|| ApiError::missing("This file is not in the agent's copy"))
}

/// A Markdown file in passages that show what changed since the user's version.
pub fn text(copies: &Copies, path: &str) -> Result<Vec<Passage>> {
    let read = |root: &Path| {
        fs::read_to_string(find(root, path)?).map_err(|_| ApiError::invalid("This is not a text"))
    };
    if kind_of(path) != Some(Kind::Text) {
        return Err(ApiError::invalid(
            "Only a Markdown file can be read this way",
        ));
    }
    Ok(passages(
        read(&copies.base()).ok().as_deref(),
        &read(&copies.work())?,
    ))
}

/// How a file is shown, `None` when it is not.
fn kind_of(path: &str) -> Option<Kind> {
    match extension(path).as_str() {
        "html" | "htm" => Some(Kind::Page),
        "md" => Some(Kind::Text),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" => Some(Kind::Picture),
        _ => None,
    }
}

/// Whether a web page can be made of it.
fn is_part(path: &str) -> bool {
    PARTS.contains(&extension(path).as_str())
}

/// Ending of a file name, in lower case.
fn extension(path: &str) -> String {
    Path::new(path)
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

/// Last change of a file, in Unix seconds.
fn modified(file: &Path) -> Option<f64> {
    let at = file.metadata().ok()?.modified().ok()?;
    Some(
        at.duration_since(SystemTime::UNIX_EPOCH)
            .ok()?
            .as_secs_f64(),
    )
}

/// A path, ready for an address.
fn encoded(path: &str) -> String {
    use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
    const KEPT: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'/')
        .remove(b'.')
        .remove(b'-')
        .remove(b'_')
        .remove(b'~');
    utf8_percent_encode(path, KEPT).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fennec_core::changes::Mark;
    use std::time::Duration;

    fn setup(files: &[&str]) -> (tempfile::TempDir, Copies, Conversation) {
        let dir = tempfile::tempdir().unwrap();
        let copies = Copies::new(dir.path().join("c"));
        copies.create(None).unwrap();
        files.iter().for_each(|file| write(&copies, file, "x"));
        (
            dir,
            copies,
            Conversation {
                id: "c_0a0a0a0a".into(),
                ..Conversation::default()
            },
        )
    }

    fn write(copies: &Copies, file: &str, text: &str) {
        let path = copies.work().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn paths(pages: &Pages) -> Vec<&str> {
        pages.pages.iter().map(|page| page.path.as_str()).collect()
    }

    #[test]
    fn everything_to_look_at_is_listed_pages_first() {
        let files = ["b.png", "z.md", "docs/index.md", "main.rs", "site/a b.html"];
        let (_dir, copies, mut c) = setup(&files);
        let made_now = made(&c, &copies, 4780);
        assert_eq!(
            paths(&made_now),
            ["site/a b.html", "docs/index.md", "z.md", "b.png"]
        );
        assert_eq!(
            made_now.pages[0].url,
            "http://0a0a0a0a.localhost:4780/site/a%20b.html"
        );
        write(&copies, APP, "x");
        assert_eq!(paths(&made(&c, &copies, 1))[..2], [APP, "site/a b.html"]);
        c.created = f64::MAX;
        assert_eq!(paths(&made(&c, &copies, 1)), [APP]);
    }

    #[test]
    fn a_picture_shown_in_the_talk_is_there_too() {
        let (_dir, copies, c) = setup(&[".fennec/fox.png", ".fennec/draw.html"]);
        let shown = made(&c, &copies, 4780);
        assert_eq!(paths(&shown), [".fennec/fox.png"]);
        assert_eq!(
            shown.pages[0].url,
            "http://0a0a0a0a.localhost:4780/.fennec/fox.png"
        );
    }

    #[test]
    fn the_screens_of_a_mock_up_are_one_thing_to_look_at() {
        let shop = ".fennec/mockups/shop";
        let (_dir, copies, mut c) = setup(&["a.html", ".fennec/mockups/empty/style.css"]);
        write(
            &copies,
            &format!("{shop}/01-home.html"),
            r#"<meta name="viewport" content="width=390, height=844">"#,
        );
        for file in ["02-a b.html", "style.css", "logo.png"] {
            write(&copies, &format!("{shop}/{file}"), "x");
        }
        let style = fs::File::open(copies.work().join(shop).join("style.css")).unwrap();
        let later = SystemTime::now() + Duration::from_secs(100);
        style.set_modified(later).unwrap();
        let shown = made(&c, &copies, 4780);
        assert_eq!(paths(&shown), [shop, "a.html"]);
        let board = shown.pages[0].board.as_ref().unwrap();
        let sizes: Vec<_> = board.screens.iter().map(|one| one.wide).collect();
        assert_eq!(sizes, [390, 1280]);
        assert_eq!(
            board.screens[1].url,
            "http://0a0a0a0a.localhost:4780/.fennec/mockups/shop/02-a%20b.html"
        );
        // The style changed last: every screen did.
        assert!(board.screens.iter().all(|one| one.at == shown.pages_at));
        c.created = f64::MAX;
        assert!(made(&c, &copies, 1).pages.is_empty());
    }

    #[test]
    fn a_mock_up_reads_and_deletes_nothing_through_a_link() {
        let (dir, copies, c) = setup(&[".fennec/mockups/shop/a.html"]);
        let (work, theirs) = (copies.work(), dir.path().join("theirs"));
        fs::create_dir_all(theirs.join("mockups/trap")).unwrap();
        let kept = theirs.join("mockups/trap/b.html");
        fs::write(&kept, "x").unwrap();
        let link = work.join(".fennec/mockups/shop/b.html");
        std::os::unix::fs::symlink(&kept, link).unwrap();
        let screens = |shown: Pages| shown.pages[0].board.as_ref().unwrap().screens.len();
        assert_eq!(screens(made(&c, &copies, 1)), 1);
        delete(&work, ".fennec/mockups/shop").unwrap();
        assert!(!work.join(".fennec/mockups/shop").exists() && kept.exists());

        fs::rename(work.join(".fennec"), work.join("old")).unwrap();
        std::os::unix::fs::symlink(&theirs, work.join(".fennec")).unwrap();
        assert!(made(&c, &copies, 1).pages.is_empty());
        assert!(delete(&work, ".fennec/mockups/trap").is_err() && kept.exists());
    }

    #[test]
    fn what_answers_the_last_request_comes_first() {
        let (_dir, copies, mut c) = setup(&["index.html", "new.md"]);
        fs::File::open(copies.work().join("index.html"))
            .and_then(|file| file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(10)))
            .unwrap();
        c.say(Role::User, "again", 20.0);
        let shown = made(&c, &copies, 1);
        assert_eq!(paths(&shown), ["new.md", "index.html"]);
    }

    #[test]
    fn nothing_secret_nor_outside_is_served() {
        let (dir, copies, _) = setup(&["index.html", ".env", ".git/config", "sub/index.html"]);
        fs::write(dir.path().join("out.html"), "x").unwrap();
        std::os::unix::fs::symlink(dir.path().join("out.html"), copies.work().join("link.html"))
            .unwrap();
        let work = copies.work();
        assert!(find(&work, "/").is_ok() && find(&work, "/sub/").is_ok());
        for path in [
            "/.env",
            "/.git/config",
            "/link.html",
            "/../out.html",
            "/nope",
        ] {
            assert_eq!(find(&work, path).unwrap_err().status, 404, "{path}");
        }
    }

    #[test]
    fn a_text_shows_what_changed_since_the_users_version() {
        let (_dir, copies, _) = setup(&["main.rs"]);
        write(&copies, "a.md", "One\n\nTwo\n");
        assert!(
            text(&copies, "a.md")
                .unwrap()
                .iter()
                .all(|passage| passage.mark == Mark::Same)
        );
        fs::write(copies.base().join("a.md"), "One\n").unwrap();
        assert!(
            text(&copies, "a.md")
                .unwrap()
                .iter()
                .any(|passage| passage.mark == Mark::New)
        );
        assert_eq!(text(&copies, "main.rs").unwrap_err().status, 400);
    }
}

//! Tools lent by who runs the engine: the call goes out of the sandbox, and only what it gives comes in.

use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use fennec_core::step::{Detail, Form, Gave};
use serde_json::Value;

use crate::protocol::Returned;
use crate::tools::shell::output;
use crate::tools::{Output, files};

/// The pictures a model can be shown.
const PICTURES: [&str; 4] = ["image/png", "image/jpeg", "image/webp", "image/gif"];

/// What the model reads and sees of a call. A long text is kept whole in `outputs`, under the name of the `asked` call.
pub fn received(
    returned: Returned,
    asked: &str,
    outputs: &Path,
    sees: bool,
) -> Result<Output, String> {
    let file = files::kept(outputs, asked, "txt");
    let cut = output::cut(&returned.text, &file);
    let mut text = if cut == returned.text {
        cut
    } else {
        // On several lines, or grep would only find all of it at once.
        let whole = readable(returned.text);
        files::write(&file, &whole)?;
        output::cut(&whole, &file)
    };
    if returned.failed {
        return Err(text);
    }
    let picture = returned.picture.and_then(|shot| {
        let mime = PICTURES.into_iter().find(|mime| *mime == shot.mime)?;
        Some((mime, STANDARD.decode(shot.data).ok()?))
    });
    if picture.is_some() && !sees {
        text.push_str("\n[It gave a picture, which you cannot see. The user can.]");
    }
    let mut output = Output::from(text.trim_start().to_owned());
    if let Some(code) = returned.exit {
        output.gave = Gave::Exit { code: Some(code) };
        output.shown = Some(Detail::new(Form::Output, &output.text));
    }
    output.picture = picture;
    if !sees {
        // The user still sees it.
        let shown = output.detail("");
        output.shown = Some(shown);
        output.picture = None;
    }
    Ok(output)
}

/// The same text, JSON being written on several lines.
fn readable(text: String) -> String {
    let read = serde_json::from_str::<Value>(&text);
    let written = read.and_then(|value| serde_json::to_string_pretty(&value));
    written.unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use fennec_core::step::Shot;
    use serde_json::json;

    use super::*;

    fn returned(text: &str) -> Returned {
        Returned {
            text: text.into(),
            ..Returned::default()
        }
    }

    #[test]
    fn a_failure_is_for_the_model_to_read() {
        let failed = Returned {
            failed: true,
            ..returned("no such metric")
        };
        let read = received(failed, "a", Path::new("/nope"), true);
        assert_eq!(read, Err("no such metric".into()));
    }

    #[test]
    fn a_command_tells_how_it_ended() {
        let ran = Returned {
            exit: Some(3),
            ..returned("no such file\n[exit code 3]")
        };
        let mut read = received(ran, "a", Path::new("/nope"), true).unwrap();
        assert_eq!(read.gave, Gave::Exit { code: Some(3) });
        assert_eq!(read.detail("a").form, Form::Output);
    }

    #[test]
    fn a_long_answer_is_kept_whole_where_it_can_be_searched() {
        let outputs = tempfile::tempdir().unwrap();
        let rows: Vec<_> = (0..9000).map(|row| json!({ "row": row })).collect();
        let long = returned(&json!(rows).to_string());
        let read = received(long, "a", outputs.path(), true).unwrap().text;
        assert!(read.len() < 40_000 && read.contains("lines hidden"));
        let file = files::kept(outputs.path(), "a", "txt");
        assert!(read.contains(&file.display().to_string()));
        let kept = std::fs::read_to_string(file).unwrap();
        assert!(kept.lines().any(|line| line.trim() == "\"row\": 4500"));
    }

    #[test]
    fn a_picture_is_seen_by_who_can() {
        let shot = |mime: &str| Returned {
            picture: Some(Shot {
                mime: mime.into(),
                data: STANDARD.encode("dots"),
            }),
            ..returned("")
        };
        let read = |mime, sees| received(shot(mime), "a", Path::new("/nope"), sees).unwrap();
        assert_eq!(
            read("image/png", true).picture,
            Some(("image/png", b"dots".to_vec()))
        );
        let mut blind = read("image/png", false);
        assert!(blind.picture.is_none() && blind.text.contains("cannot see"));
        assert!(blind.detail("a").picture.is_some(), "the user sees it");
        assert!(read("text/html", true).picture.is_none());
    }
}

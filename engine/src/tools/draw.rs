//! Makes a picture with the image model.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use fennec_core::step::{Detail, Form};
use serde_json::{Value, json};
use ureq::Agent;

use crate::protocol::Painter;
use crate::tools::args::Args;
use crate::tools::{Output, Tool, files, shot};

/// Longest wait for a picture: the graphics card is shared with the model that asks.
const TIMEOUT: Duration = Duration::from_secs(900);
/// Size of a side when none is asked, and its limits.
const SIDE: (usize, usize, usize) = (1024, 256, 2048);
/// Sizes image models take are multiples of this.
const STEP: usize = 16;
/// Largest answer read.
const LARGEST: u64 = 50_000_000;
/// What is told when the model cannot start from a picture.
const NO_EDITS: &str = "This image model cannot start from a picture: describe the whole picture instead, and tell the user it is a new one, not the same.";
/// The name of the file field that holds the picture.
const FIELD: &str = "image[]";

/// The tool.
pub struct Draw {
    /// The folder of the work.
    pub work: PathBuf,
    /// The image model, when there is one.
    pub painter: Option<Painter>,
    /// The model can look at pictures.
    pub sees: bool,
}

impl Draw {
    /// The agent that asks: it waits long, and a bad answer is read as a value, not as an error.
    fn agent() -> Agent {
        Agent::from(
            Agent::config_builder()
                .timeout_global(Some(TIMEOUT))
                .http_status_as_error(false)
                .build(),
        )
    }

    /// The reason told when the model does not answer as asked.
    fn failed(error: ureq::Error) -> String {
        format!("The image model did not answer: {error}.")
    }

    /// The picture in the answer of the model, or the reason there is none. Both calls answer the same way.
    fn picture(mut answer: ureq::http::Response<ureq::Body>) -> Result<Vec<u8>, String> {
        let status = answer.status();
        let body = answer.body_mut().with_config().limit(LARGEST);
        let said = body.read_json::<Value>().map_err(Self::failed)?;
        said["data"][0]["b64_json"]
            .as_str()
            .and_then(|picture| STANDARD.decode(picture).ok())
            .ok_or_else(|| {
                format!(
                    "The image model gave no picture ({status}): {}",
                    said["error"]
                )
            })
    }

    /// Asks the image model for a picture that is new.
    fn ask(painter: &Painter, prompt: &str, size: &str) -> Result<Vec<u8>, String> {
        let answer = Self::agent()
            .post(&format!(
                "{}/images/generations",
                painter.url.trim_end_matches('/')
            ))
            .send_json(json!({
                "model": painter.id, "prompt": prompt, "size": size, "n": 1, "response_format": "b64_json",
            }))
            .map_err(Self::failed)?;
        Self::picture(answer)
    }

    /// Asks the image model for the picture that is given, changed as the prompt says.
    fn edit(
        painter: &Painter,
        prompt: &str,
        size: &str,
        from: &Path,
        picture: &[u8],
    ) -> Result<Vec<u8>, String> {
        let boundary = boundary(prompt, picture.len());
        let body = edits(&boundary, painter, prompt, size, from, picture);
        let answer = Self::agent()
            .post(&format!(
                "{}/images/edits",
                painter.url.trim_end_matches('/')
            ))
            .header(
                "content-type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .send(&body[..])
            .map_err(Self::failed)?;
        if matches!(answer.status().as_u16(), 404 | 405) {
            return Err(NO_EDITS.to_string());
        }
        Self::picture(answer)
    }
}

impl Tool for Draw {
    fn name(&self) -> &'static str {
        "draw"
    }

    fn about(&self) -> &'static str {
        "Makes a picture with the image model, and shows it to you. Describe it at length, in English: \
         subject, place, light, framing, style. To change a picture that exists, give it in `from`: without it \
         the picture is a new one, never the same. It takes from half a minute to a few minutes."
    }

    fn takes(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "prompt": { "type": "string", "description": "What the picture shows" },
                "path": { "type": "string", "description": "Where to write it, like .fennec/name.png" },
                "width": { "type": "integer", "description": "1024 when not given" },
                "height": { "type": "integer", "description": "1024 when not given" },
                "from": { "type": "string", "description": "A picture to start from, as a path: the new one keeps what it shows and changes only what the prompt asks. Give it whenever the user wants the same picture changed." },
            },
            "required": ["prompt", "path"],
        })
    }

    fn run(&self, args: &Args) -> Result<Output, String> {
        let (prompt, path) = (args.text("prompt")?, args.text("path")?);
        let from = args.text("from").ok().filter(|from| !from.is_empty());
        let painter = self.painter.as_ref().ok_or(
            "No model that makes pictures is known. Tell the user: once a model server that has one is given to Fennec \
             (FENNEC_MODEL_URL, and FENNEC_IMAGE_MODEL when it does not say what the model makes), they can ask again. \
             Do not look for another way.",
        )?;
        let starting = match from {
            Some(from) => {
                let at = files::locate(&self.work, from);
                let bytes = files::bytes(&at)?;
                Some((from, at, bytes))
            }
            None => None,
        };
        let (usual, least, most) = SIDE;
        let asked = args.count("width").is_some() || args.count("height").is_some();
        let own = if asked {
            (usual, usual)
        } else {
            starting
                .as_ref()
                .and_then(|(_, _, bytes)| png_size(bytes))
                .unwrap_or((usual, usual))
        };
        let side = |name: &str, usual: usize| {
            args.count(name).unwrap_or(usual).clamp(least, most) / STEP * STEP
        };
        let size = format!("{}x{}", side("width", own.0), side("height", own.1));
        let picture = match starting.as_ref() {
            Some((_, at, bytes)) => Self::edit(painter, prompt, &size, at, bytes)?,
            None => Self::ask(painter, prompt, &size)?,
        };
        let path = files::locate(&self.work, path);
        files::write(&path, &picture)?;
        let text = match starting.as_ref() {
            Some((from, _, _)) => {
                format!("Made {} ({size}), starting from {from}.", path.display())
            }
            None => format!("Made {} ({size}).", path.display()),
        };
        Ok(Output {
            shown: Some(Detail {
                picture: Some(shot("image/png", &picture)),
                ..Detail::new(Form::Plain, &text)
            }),
            picture: self.sees.then_some(("image/png", picture)),
            ..Output::from(text)
        })
    }
}

/// A boundary no field can hold: "fennec" and 32 hex chars of a hash of the prompt and of the length of the
/// picture, so the two never meet in the text and two calls do not share one.
fn boundary(prompt: &str, length: usize) -> String {
    let mut hasher = DefaultHasher::new();
    prompt.hash(&mut hasher);
    length.hash(&mut hasher);
    format!("fennec{:032x}", hasher.finish())
}

/// What the model is told the picture is, by its name.
fn kind(name: &str) -> &'static str {
    match name
        .rsplit_once('.')
        .map_or("", |(_, last)| last)
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
}

/// One text field of the body, with the boundary that ends the ones before.
fn field(body: &mut Vec<u8>, boundary: &str, name: &str, value: &str) {
    body.extend_from_slice(
        format!(
            "--{boundary}\r\ncontent-disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
        )
        .as_bytes(),
    );
}

/// The body of the edits call, made by hand: ureq has no multipart here.
fn edits(
    boundary: &str,
    painter: &Painter,
    prompt: &str,
    size: &str,
    from: &Path,
    picture: &[u8],
) -> Vec<u8> {
    let name = from
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("picture.png");
    let mut body = Vec::new();
    field(&mut body, boundary, "model", &painter.id);
    field(&mut body, boundary, "prompt", prompt);
    field(&mut body, boundary, "size", size);
    field(&mut body, boundary, "n", "1");
    field(&mut body, boundary, "response_format", "b64_json");
    body.extend_from_slice(
        format!(
            "--{boundary}\r\ncontent-disposition: form-data; name=\"{FIELD}\"; filename=\"{name}\"\r\ncontent-type: {}\r\n\r\n",
            kind(name)
        )
        .as_bytes(),
    );
    body.extend_from_slice(picture);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

/// The size of a PNG, read from its header, when what is given is one.
fn png_size(bytes: &[u8]) -> Option<(usize, usize)> {
    const SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
    if bytes.len() < 24 || bytes[..8] != SIGNATURE {
        return None;
    }
    let side =
        |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let width = usize::try_from(side(16)).ok()?;
    let height = usize::try_from(side(20)).ok()?;
    Some((width, height))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::testing::serve_once;
    use crate::tools::testing::args;

    fn draw(server: Option<String>, work: &Path) -> Result<Output, String> {
        let painter = server.map(|url| Painter {
            url,
            id: "flux".into(),
        });
        let tool = Draw {
            work: work.into(),
            painter,
            sees: true,
        };
        tool.run(&args(
            json!({ "prompt": "a fox", "path": ".fennec/fox.png", "width": 1000 }),
        ))
    }

    /// Runs the tool with the given call.
    fn draw_with(server: Option<String>, work: &Path, call: Value) -> Result<Output, String> {
        let painter = server.map(|url| Painter {
            url,
            id: "flux".into(),
        });
        let tool = Draw {
            work: work.into(),
            painter,
            sees: true,
        };
        tool.run(&args(call))
    }

    /// A PNG of the given size, with bytes after the header.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = vec![137, 80, 78, 71, 13, 10, 26, 10];
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(b"and the rest of the picture");
        bytes
    }

    #[test]
    fn a_picture_is_written_and_shown() {
        let work = tempfile::tempdir().unwrap();
        let (server, asked) = serve_once("200 OK", r#"{"data":[{"b64_json":"Zm94"}]}"#);
        let made = draw(Some(server), work.path()).unwrap();
        let asked: Value = serde_json::from_slice(&asked.join().unwrap()).unwrap();
        assert_eq!(asked["model"], "flux");
        assert!(made.text.ends_with("fox.png (992x1024)."));
        assert_eq!(made.picture, Some(("image/png", b"fox".to_vec())));
        assert_eq!(made.shown.unwrap().picture.unwrap().data, "Zm94");
        assert_eq!(
            std::fs::read(work.path().join(".fennec/fox.png")).unwrap(),
            b"fox"
        );
    }

    #[test]
    fn without_a_picture_the_reason_is_told() {
        let work = tempfile::tempdir().unwrap();
        assert!(
            draw(None, work.path())
                .unwrap_err()
                .contains("No model that makes pictures")
        );
        let refuses = serve_once("400 Bad Request", r#"{"error":"too large"}"#).0;
        assert!(
            draw(Some(refuses), work.path())
                .unwrap_err()
                .contains("too large")
        );
    }

    #[test]
    fn a_picture_is_changed_and_keeps_its_size() {
        let work = tempfile::tempdir().unwrap();
        let from = png(512, 768);
        files::write(&work.path().join(".fennec/fox.png"), &from).unwrap();
        let (server, asked) = serve_once("200 OK", r#"{"data":[{"b64_json":"Zm94"}]}"#);
        let made = draw_with(
            Some(server),
            work.path(),
            json!({ "prompt": "a fox", "path": ".fennec/fox.png", "from": ".fennec/fox.png" }),
        )
        .unwrap();
        let asked = asked.join().unwrap();
        let has = |needle: &[u8]| asked.windows(needle.len()).any(|part| part == needle);
        assert!(has(b"name=\"image[]\""));
        assert!(has(b"name=\"prompt\""));
        assert!(has(b"flux"));
        assert!(has(b"512x768"));
        assert!(has(&from));
        assert!(made.text.ends_with("starting from .fennec/fox.png."));
        assert!(made.text.contains("(512x768)"));
    }

    #[test]
    fn a_picture_that_is_not_there_asks_nothing() {
        let work = tempfile::tempdir().unwrap();
        let (server, asked) = serve_once("200 OK", r#"{"data":[{"b64_json":"Zm94"}]}"#);
        let error = draw_with(
            Some(server),
            work.path(),
            json!({ "prompt": "a fox", "path": ".fennec/fox.png", "from": ".fennec/gone.png" }),
        )
        .unwrap_err();
        assert!(error.contains("gone.png"));
        assert!(!asked.is_finished());
    }

    #[test]
    fn a_model_that_cannot_start_from_a_picture_says_so() {
        let work = tempfile::tempdir().unwrap();
        files::write(&work.path().join(".fennec/fox.png"), png(512, 768)).unwrap();
        let (server, _asked) = serve_once("404 Not Found", r#"{"error":"no edits"}"#);
        let error = draw_with(
            Some(server),
            work.path(),
            json!({ "prompt": "a fox", "path": ".fennec/fox.png", "from": ".fennec/fox.png" }),
        )
        .unwrap_err();
        assert_eq!(error, NO_EDITS);
    }

    #[test]
    fn only_a_png_has_a_size_read() {
        assert_eq!(png_size(b"not a picture at all"), None);
        assert_eq!(png_size(&png(512, 768)), Some((512, 768)));
    }
}

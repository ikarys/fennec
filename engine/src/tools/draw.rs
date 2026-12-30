//! Makes a picture with the image model of this machine.

use std::path::PathBuf;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use fennec_core::step::{Detail, Form};
use serde_json::{Value, json};
use ureq::Agent;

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

/// The tool.
pub struct Draw {
    /// The folder of the work.
    pub work: PathBuf,
    /// Where the image model answers, when one runs.
    pub server: Option<String>,
    /// The model can look at pictures.
    pub sees: bool,
}

impl Draw {
    /// Asks the image model for a picture.
    fn ask(&self, server: &str, prompt: &str, size: &str) -> Result<Vec<u8>, String> {
        let failed = |error: ureq::Error| format!("The image model did not answer: {error}.");
        let agent = Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .http_status_as_error(false)
            .build();
        let mut answer = Agent::from(agent)
            .post(format!(
                "{}/images/generations",
                server.trim_end_matches('/')
            ))
            .send_json(
                json!({ "prompt": prompt, "size": size, "n": 1, "response_format": "b64_json" }),
            )
            .map_err(failed)?;
        let status = answer.status();
        let body = answer.body_mut().with_config().limit(LARGEST);
        let said = body.read_json::<Value>().map_err(failed)?;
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
}

impl Tool for Draw {
    fn name(&self) -> &'static str {
        "draw"
    }

    fn about(&self) -> &'static str {
        "Makes a picture with the image model of this machine, and shows it to you. Describe it at length, in English: \
         subject, place, light, framing, style. It takes from half a minute to a few minutes."
    }

    fn takes(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "prompt": { "type": "string", "description": "What the picture shows" },
                "path": { "type": "string", "description": "Where to write it, like .fennec/name.png" },
                "width": { "type": "integer", "description": "1024 when not given" },
                "height": { "type": "integer", "description": "1024 when not given" },
            },
            "required": ["prompt", "path"],
        })
    }

    fn run(&self, args: &Args) -> Result<Output, String> {
        let (prompt, path) = (args.text("prompt")?, args.text("path")?);
        let server = self.server.as_deref().ok_or(
            "No image model runs on this machine. Tell the user: they can start one in Hominfer, then ask again. Do not \
             look for another way.",
        )?;
        let side = |name| {
            let (usual, least, most) = SIDE;
            args.count(name).unwrap_or(usual).clamp(least, most) / STEP * STEP
        };
        let size = format!("{}x{}", side("width"), side("height"));
        let picture = self.ask(server, prompt, &size)?;
        let path = files::locate(&self.work, path);
        files::write(&path, &picture)?;
        let text = format!("Made {} ({size}).", path.display());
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::testing::serve_once;
    use crate::tools::testing::args;

    fn draw(server: Option<String>, work: &Path) -> Result<Output, String> {
        let tool = Draw {
            work: work.into(),
            server,
            sees: true,
        };
        tool.run(&args(
            json!({ "prompt": "a fox", "path": ".fennec/fox.png", "width": 1000 }),
        ))
    }

    #[test]
    fn a_picture_is_written_and_shown() {
        let work = tempfile::tempdir().unwrap();
        let server = serve_once("200 OK", r#"{"data":[{"b64_json":"Zm94"}]}"#).0;
        let made = draw(Some(server), work.path()).unwrap();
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
                .contains("No image model runs")
        );
        let refuses = serve_once("400 Bad Request", r#"{"error":"too large"}"#).0;
        assert!(
            draw(Some(refuses), work.path())
                .unwrap_err()
                .contains("too large")
        );
    }
}
